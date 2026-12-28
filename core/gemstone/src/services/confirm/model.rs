use super::error::{GemConfirmError, GemConfirmErrorInfo};
use super::header::GemConfirmHeader;
use super::rules::{ConfirmInput, approval_value_from, balance_change_rows};
use super::swap::ConfirmSwapQuote;
use crate::fee::GemCustomFeeSession;
use crate::formatted_number::GemFormattedNumber;
use crate::models::button::GemButtonState;
use crate::models::custom_types::{GemBigInt, GemBigUint};
use crate::models::list::{GemAddressRow, GemInfoTopic, GemListRow, GemListRowTitle};
use crate::models::transaction::GemFeeOptionItem;
use crate::services::assets::icon::asset_icon;
use crate::services::assets::model::{GemAssetItemRow, GemFeeAmount, GemFeeText, GemValueHeader};
use crate::services::balance::GemAssetBalance;
use crate::services::error_text::GemErrorText;
use crate::services::localization::GemLocalizedText;
use crate::services::perpetual::model::GemPerpetualConfirmDetails;
use crate::services::simulation::{address_requests, named_payload_rows, payload_fields, payload_rows};
use crate::services::swap::model::{GemSwapDetails, GemSwapPairSelection};
use crate::services::transfer::GemTransferData;
use crate::services::transfer::model::GemConfirmTitle;
use crate::services::transfer::rules::TransferInput;
use crate::services::wallet::GemKeystoreAuthentication;
use number_formatter::ValueStyle;
use primitives::{
    Account, AddressName, Asset, AssetId, BlockExplorerLink, Chain, ChainAddress, FeePriority, FeeRate, FeeUnitType, GasPriceType, SimulationPayloadFieldDisplay, SimulationResult, TransactionFee, TransactionInputType,
    TransactionLoadMetadata, TransferAmount, Wallet,
};
use primitives::{AssetPrice, Currency, PaymentVerification};
use swapper::Quote;

#[derive(Debug, Clone)]
pub struct GemConfirmInput {
    pub from: Account,
    pub transfer: GemTransferData,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemConfirmFeeSelection {
    Priority { priority: FeePriority },
    Custom { base_fee: Option<GemBigInt>, rate: Option<GemBigInt> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct GemConfirmLoadOptions {
    pub fee_selection: GemConfirmFeeSelection,
    pub fee_asset_id: Option<AssetId>,
    pub asset_id: Option<AssetId>,
}

impl GemConfirmLoadOptions {
    pub(super) fn initial(transfer: &GemTransferData) -> Self {
        Self {
            fee_selection: GemConfirmFeeSelection::Priority { priority: transfer.default_fee_priority() },
            fee_asset_id: None,
            asset_id: None,
        }
    }

    pub(super) fn with_held_fee_asset(&self, fee_asset_id: &AssetId, fee_assets: &[GemFeeAsset]) -> Self {
        if self.fee_asset_id.is_some() || fee_assets.iter().any(|fee_asset| fee_asset.asset.id == *fee_asset_id) {
            return self.clone();
        }
        Self {
            fee_asset_id: fee_assets.first().map(|fee_asset| fee_asset.asset.id.clone()),
            ..self.clone()
        }
    }

    pub(super) fn on_fee_change(&self, change: GemNetworkFeeChange, loaded_fee_asset: Option<AssetId>) -> GemConfirmLoadOptions {
        let options = match change.selection {
            Some(fee_selection) => Self { fee_selection, ..self.clone() },
            None => self.clone(),
        };
        match change.fee_asset_id {
            Some(picked) => options.on_fee_asset(picked, loaded_fee_asset),
            None => options,
        }
    }

    fn on_fee_asset(&self, picked: AssetId, loaded_fee_asset: Option<AssetId>) -> GemConfirmLoadOptions {
        let current = self.fee_asset_id.clone().or(loaded_fee_asset);
        if current.as_ref() == Some(&picked) {
            return self.clone();
        }
        Self { fee_asset_id: Some(picked), ..self.clone() }
    }

    pub(super) fn on_payment_asset(&self, picked: AssetId, transfer: &GemTransferData) -> GemConfirmLoadOptions {
        let current = self.asset_id.clone().unwrap_or_else(|| transfer.input_asset().id);
        if !super::rules::asset_pick_needs_reload(&current, &picked, transfer.verification().as_ref()) {
            return self.clone();
        }
        let options = if picked.chain == current.chain { self.clone() } else { Self::initial(transfer) };
        Self { asset_id: Some(picked), ..options }
    }
}

#[derive(Debug, Clone)]
pub struct GemConfirmData {
    pub input: GemConfirmInput,
    pub fee: TransactionFee,
    pub fee_selection: GemConfirmFeeSelection,
    pub fee_rates: Vec<FeeRate>,
    pub base_fee: Option<GemBigInt>,
    pub metadata: TransactionLoadMetadata,
    pub simulation: Option<SimulationResult>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemSubmitResult {
    pub transaction_id: Option<String>,
    pub message: Option<GemSubmitMessage>,
}

impl GemSubmitResult {
    pub(super) fn new(results: &[String], message: Option<GemSubmitMessage>) -> Self {
        Self {
            transaction_id: results.last().cloned(),
            message,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemSubmitMessage {
    Warning { text: GemErrorText },
    Confirmed { text: GemLocalizedText },
}

#[derive(Debug, Clone)]
pub struct SendInput {
    pub wallet: Wallet,
    pub confirm: GemConfirmData,
    pub value: GemBigInt,
    pub network_fee: GemBigInt,
    pub simulation: Option<SimulationResult>,
    pub swap_quote: Option<Quote>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemAcquireAsset {
    pub options: Vec<GemAcquireOption>,
    pub buy_amount: Option<i32>,
    pub swap_pair: GemSwapPairSelection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum GemAcquireOption {
    Buy,
    Swap,
    Receive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GemConfirmMetadata {
    pub asset_balance: GemAssetBalance,
    pub fee_asset_balance: GemAssetBalance,
    pub prices: Vec<AssetPrice>,
}

impl GemConfirmMetadata {
    pub fn price(&self, asset_id: AssetId) -> Option<AssetPrice> {
        self.prices.iter().find(|price| price.asset_id == asset_id).cloned()
    }

    pub fn asset_price(&self) -> Option<AssetPrice> {
        self.price(self.asset_balance.asset_id.clone())
    }

    pub fn fee_price(&self) -> Option<AssetPrice> {
        self.price(self.fee_asset_balance.asset_id.clone())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemFeeRateKind {
    Priority { priority: FeePriority },
    Custom,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemFeeRateRow {
    pub kind: GemFeeRateKind,
    pub title: GemListRowTitle,
    pub emoji: String,
    pub fee: Option<GemBigInt>,
    pub amount: Option<GemFeeAmount>,
    pub value: Option<GemLocalizedText>,
    pub is_selected: bool,
}

impl GemFeeRateRow {
    pub(super) fn new(kind: GemFeeRateKind, fee: Option<GemBigInt>, value: Option<GemLocalizedText>, is_selected: bool) -> Self {
        let (title, emoji) = match kind {
            GemFeeRateKind::Priority { priority: FeePriority::Normal } => (GemListRowTitle::NormalFee, "💎"),
            GemFeeRateKind::Priority { priority: FeePriority::Fast } => (GemListRowTitle::FastFee, "⚡️"),
            GemFeeRateKind::Custom => (GemListRowTitle::CustomFee, "⚙️"),
        };
        Self {
            kind,
            title,
            emoji: emoji.to_string(),
            fee,
            amount: None,
            value,
            is_selected,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemFeeRateRows {
    pub rows: Vec<GemFeeRateRow>,
    pub shows_options: bool,
    pub unit_type: FeeUnitType,
    pub unit_decimals: u32,
    pub selected: Option<GasPriceType>,
    pub normal: Option<GasPriceType>,
    pub base_fee: Option<GemBigInt>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemFeeAsset {
    pub asset: Asset,
    pub row: GemAssetItemRow,
}

impl GemConfirmSimulation {
    pub(super) fn address_requests(&self, chain: Chain) -> Vec<ChainAddress> {
        [address_requests(&self.primary_fields, chain), address_requests(&self.secondary_fields, chain)].concat()
    }

    pub(super) fn with_address_names(self, names: &[AddressName]) -> Self {
        Self {
            primary_fields: named_payload_rows(self.primary_fields, names),
            secondary_fields: named_payload_rows(self.secondary_fields, names),
            ..self
        }
    }

    pub(super) fn new(input_type: &TransactionInputType, simulation: &SimulationResult, assets: &[Asset], address_url: impl Fn(Chain, String) -> BlockExplorerLink) -> Self {
        let chain = input_type.transaction_asset().chain();
        let header = match input_type.approval_value() {
            Some((asset_id, value)) => assets.iter().find(|asset| asset.id == asset_id).map(|asset| GemSimulationValue::new(asset.clone(), value)),
            None => GemSimulationValue::from_simulation(simulation, assets),
        };
        let (primary_fields, secondary_fields): (Vec<_>, Vec<_>) = payload_fields(simulation.payload.clone(), header.is_some())
            .into_iter()
            .partition(|field| field.display == SimulationPayloadFieldDisplay::Primary);
        Self {
            primary_fields: payload_rows(&primary_fields, chain, &address_url),
            secondary_fields: payload_rows(&secondary_fields, chain, &address_url),
            header,
            balance_changes: balance_change_rows(&simulation.balance_changes, assets),
            has_critical_warning: simulation.has_critical_warning(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GemConfirmLoad {
    pub fee_asset: Asset,
    pub metadata: GemConfirmMetadata,
    pub fee_assets: Vec<GemFeeAsset>,
    pub simulation: GemConfirmSimulationState,
    pub address_name: Option<AddressName>,
}

#[derive(Debug, Clone)]
pub struct GemConfirmFee {
    pub formatted: GemFeeAmount,
    pub additional_fees: Vec<GemFeeOptionItem>,
}

#[derive(Debug, Clone)]
pub struct GemConfirmSimulationState {
    pub warnings: Vec<GemListRow>,
    pub simulation: Option<GemConfirmSimulation>,
}

#[derive(Debug, Clone)]
pub struct GemConfirmFeeLoad {
    pub fee_asset: Asset,
    pub metadata: GemConfirmMetadata,
    pub data: GemConfirmData,
    pub fee: GemConfirmFee,
    pub amount: Result<TransferAmount, GemConfirmError>,
}

#[derive(Debug, Clone)]
pub struct ConfirmState {
    pub load: GemConfirmLoad,
    pub transaction: Option<ConfirmTransaction>,
}

#[derive(Debug, Clone)]
pub struct ConfirmTransaction {
    pub data: GemConfirmData,
    pub fee: GemConfirmFee,
    pub amount: Result<TransferAmount, GemConfirmError>,
    pub swap_quote: Option<ConfirmSwapQuote>,
}

impl ConfirmTransaction {
    pub(super) fn send_input(&self, amount: &TransferAmount, wallet: &Wallet, requested: Option<&SimulationResult>) -> SendInput {
        SendInput {
            wallet: wallet.clone(),
            confirm: self.data.clone(),
            value: amount.value.clone(),
            network_fee: amount.network_fee.clone(),
            simulation: requested.or(self.data.simulation.as_ref()).cloned(),
            swap_quote: self.swap_quote.as_ref().map(|swap_quote| swap_quote.quote.clone()),
        }
    }
}

impl ConfirmState {
    pub(super) fn preloaded(load: GemConfirmLoad) -> Self {
        Self { load, transaction: None }
    }

    pub(super) fn sendable(&self) -> Option<(&ConfirmTransaction, &TransferAmount)> {
        if self.load.simulation.simulation.as_ref().is_some_and(|simulation| simulation.has_critical_warning) {
            return None;
        }
        let transaction = self.transaction.as_ref()?;
        Some((transaction, transaction.amount.as_ref().ok()?))
    }

    pub(super) fn has_fee_details(&self) -> bool {
        self.transaction.is_some() || self.load.shows_fee_assets()
    }

    pub(super) fn sent_value(&self) -> Option<GemBigUint> {
        self.transaction.as_ref()?.amount.as_ref().ok()?.value.to_biguint()
    }

    pub(super) fn amount_error(&self) -> Option<&GemConfirmError> {
        self.transaction.as_ref()?.amount.as_ref().err()
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemNetworkFeeScreen {
    pub fee: Option<GemFeeAmount>,
    pub is_loading: bool,
    pub additional_fees: Vec<GemFeeOptionItem>,
    pub rates: Option<GemFeeRateRows>,
    pub fee_asset: Option<GemFeeAsset>,
    pub fee_assets: Vec<GemFeeAsset>,
    pub custom: Option<GemCustomFeeSession>,
}

#[derive(Debug, Clone, Default, PartialEq, uniffi::Record)]
pub struct GemNetworkFeeChange {
    #[uniffi(default = None)]
    pub selection: Option<GemConfirmFeeSelection>,
    #[uniffi(default = None)]
    pub fee_asset_id: Option<AssetId>,
}

#[uniffi::export]
impl GemNetworkFeeScreen {
    pub fn with_change(&self, change: GemNetworkFeeChange) -> Self {
        let screen = match &change.selection {
            Some(selection) => self.with_selection(selection),
            None => self.clone(),
        };
        match change.fee_asset_id {
            Some(asset_id) => screen.with_fee_asset(&asset_id),
            None => screen,
        }
    }
}

impl GemNetworkFeeScreen {
    fn with_selection(&self, selection: &GemConfirmFeeSelection) -> Self {
        let picked = match selection {
            GemConfirmFeeSelection::Priority { priority } => GemFeeRateKind::Priority { priority: *priority },
            GemConfirmFeeSelection::Custom { .. } => GemFeeRateKind::Custom,
        };
        let Some(rates) = &self.rates else {
            return self.clone();
        };
        let amount = rates.rows.iter().find(|row| row.kind == picked).and_then(|row| row.amount.clone());
        let rows = rates
            .rows
            .iter()
            .map(|row| GemFeeRateRow {
                is_selected: row.kind == picked,
                ..row.clone()
            })
            .collect();
        Self {
            fee: amount.or_else(|| self.fee.clone()),
            rates: Some(GemFeeRateRows { rows, ..rates.clone() }),
            ..self.clone()
        }
    }

    pub(super) fn with_fee_asset(&self, asset_id: &AssetId) -> Self {
        if self.fee_asset.as_ref().is_some_and(|current| current.asset.id == *asset_id) {
            return self.clone();
        }
        let Some(picked) = self.fee_assets.iter().find(|fee_asset| fee_asset.asset.id == *asset_id) else {
            return self.clone();
        };
        Self {
            fee: None,
            is_loading: self.is_loading,
            additional_fees: vec![],
            rates: None,
            fee_asset: Some(picked.clone()),
            fee_assets: self.fee_assets.clone(),
            custom: None,
        }
    }

    pub fn fee(fee: GemFeeAmount) -> Self {
        Self {
            fee: Some(fee),
            is_loading: false,
            additional_fees: vec![],
            rates: None,
            fee_asset: None,
            fee_assets: vec![],
            custom: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemApprovalValue {
    Exact { value: GemBigUint },
    Unlimited,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemSimulationValue {
    pub asset: Asset,
    pub value: GemApprovalValue,
    pub header: GemValueHeader,
}

impl GemSimulationValue {
    pub fn new(asset: Asset, value: GemApprovalValue) -> Self {
        let title = match &value {
            GemApprovalValue::Unlimited => GemLocalizedText::UnlimitedAsset { symbol: asset.symbol.clone() },
            GemApprovalValue::Exact { value } => GemLocalizedText::Number {
                number: GemFormattedNumber::asset_amount(&GemBigInt::from(value.clone()), &asset, ValueStyle::Full),
            },
        };
        Self {
            header: GemValueHeader::asset(asset_icon(&asset.id), title, None),
            asset,
            value,
        }
    }

    pub(crate) fn from_simulation(simulation: &SimulationResult, assets: &[Asset]) -> Option<Self> {
        let header = simulation.valid_header()?;
        let asset = assets.iter().find(|asset| asset.id == header.asset_id)?.clone();
        Some(Self::new(asset, approval_value_from(header.value.as_ref(), header.is_unlimited)))
    }
}

#[derive(Debug, Clone)]
pub struct GemConfirmSimulation {
    pub primary_fields: Vec<GemListRow>,
    pub secondary_fields: Vec<GemListRow>,
    pub header: Option<GemSimulationValue>,
    pub balance_changes: Vec<GemListRow>,
    pub has_critical_warning: bool,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum GemSubmitOutcome {
    Done { result: GemSubmitResult },
    PartialBroadcast { error: GemConfirmError },
    Failed { error: GemConfirmError },
    Cancelled,
    Skipped,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemConfirmSnapshot {
    pub revision: u64,
    pub is_sending: bool,
    pub transfer: GemTransferData,
    pub action: Option<GemConfirmAction>,
    pub header: GemConfirmHeader,
    pub view_state: GemConfirmViewState,
    pub network_fee: Option<GemNetworkFeeScreen>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemConfirmAction {
    Load,
    Execute,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum GemConfirmButtonKind {
    Confirm,
    Retry,
    AccountMissing,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemConfirmButton {
    pub kind: GemConfirmButtonKind,
    pub state: GemButtonState,
    pub icon: GemKeystoreAuthentication,
}

impl GemConfirmButton {
    pub(super) fn authenticated(self, authentication: GemKeystoreAuthentication) -> Self {
        let icon = match (self.kind, self.state) {
            (GemConfirmButtonKind::Confirm, GemButtonState::Enabled) => authentication,
            _ => GemKeystoreAuthentication::None,
        };
        Self { icon, ..self }
    }
}

impl GemConfirmLoad {
    pub(super) fn fee_asset_row(&self, currency: Currency) -> GemAssetItemRow {
        super::rules::fee_asset_row(&self.fee_asset, &self.metadata.fee_asset_balance, self.metadata.fee_price().map(|price| price.price), &currency)
    }

    pub(super) fn shows_fee_assets(&self) -> bool {
        self.fee_assets.iter().any(|fee_asset| fee_asset.asset.id != self.fee_asset.id)
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
#[allow(clippy::large_enum_variant)]
pub enum GemConfirmFeeValue {
    Loading,
    Ready { text: GemFeeText },
    Unavailable { text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemConfirmRowLink {
    None,
    Enabled,
    Disabled,
}

impl GemConfirmRowLink {
    pub(super) fn new(has_details: bool) -> Self {
        match has_details {
            true => Self::Enabled,
            false => Self::None,
        }
    }

    pub(super) fn closed(self, is_closed: bool) -> Self {
        match (self, is_closed) {
            (Self::Enabled, true) => Self::Disabled,
            (link, _) => link,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemConfirmFeeRow {
    pub title: GemListRowTitle,
    pub value: GemConfirmFeeValue,
    pub info: GemInfoTopic,
    pub link: GemConfirmRowLink,
}

impl GemConfirmFeeRow {
    pub(super) fn new(value: GemConfirmFeeValue, fee_asset: Asset, link: GemConfirmRowLink) -> Self {
        Self {
            title: GemListRowTitle::NetworkFee,
            value,
            info: GemInfoTopic::NetworkFee { asset: fee_asset },
            link,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
#[allow(clippy::large_enum_variant)]
pub enum GemConfirmSection {
    Header,
    Notice { row: GemListRow },
    Details { rows: Vec<GemConfirmRowContent> },
    Message { text: String },
    Warnings { rows: Vec<GemListRow> },
    Payload { primary: Vec<GemListRow>, secondary: Vec<GemListRow> },
    BalanceChanges { rows: Vec<GemListRow> },
    NetworkFee,
    Verification,
    Error { error: GemConfirmError, info: Option<GemConfirmErrorInfo> },
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
#[allow(clippy::large_enum_variant)]
pub enum GemConfirmDetails {
    Swap { details: GemSwapDetails },
    Perpetual { details: GemPerpetualConfirmDetails },
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemConfirmViewState {
    pub button: GemConfirmButton,
    pub fee_row: GemConfirmFeeRow,
    pub title: GemConfirmTitle,
    pub verification: Option<PaymentVerification>,
    pub sections: Vec<GemConfirmSection>,
    pub sheet: Option<GemConfirmErrorInfo>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::known_assets::{TEMPO_BRIDGED_USDC, TEMPO_PATHUSD, TEMPO_USDT0};
    use primitives::{ApplicationMetadata, ApprovalData, DateTime, SimulationHeader, SimulationPayloadField, SimulationPayloadFieldKind, SimulationPayloadValue, TransferDataExtra};

    fn explorer_link(_: Chain, _: String) -> BlockExplorerLink {
        BlockExplorerLink { name: String::new(), link: String::new() }
    }

    fn simulation_details(input_type: TransactionInputType, simulation: &SimulationResult, assets: &[Asset]) -> GemConfirmSimulation {
        GemConfirmSimulation::new(&input_type, simulation, assets, explorer_link)
    }

    #[test]
    fn test_the_value_and_token_rows_give_way_only_to_a_header_the_screen_shows() {
        let asset = Asset::mock_erc20();
        let field = |kind| SimulationPayloadField::standard(kind, SimulationPayloadValue::text("1"), SimulationPayloadFieldDisplay::Primary);
        let simulation = SimulationResult {
            header: Some(SimulationHeader {
                asset_id: asset.id.clone(),
                value: Some(1u32.into()),
                is_unlimited: false,
            }),
            ..SimulationResult::new(vec![], vec![field(SimulationPayloadFieldKind::Value), field(SimulationPayloadFieldKind::Token), field(SimulationPayloadFieldKind::Spender)])
        };
        let generic = TransactionInputType::Generic {
            asset: asset.clone(),
            metadata: ApplicationMetadata::mock(),
            extra: TransferDataExtra::default(),
        };
        let approval = TransactionInputType::TokenApprove {
            asset: asset.clone(),
            approval_data: ApprovalData::mock(),
        };
        let spender_only = payload_rows(&[field(SimulationPayloadFieldKind::Spender)], asset.chain(), explorer_link);

        let shown = simulation_details(generic.clone(), &simulation, std::slice::from_ref(&asset));
        assert!(shown.header.is_some());
        assert_eq!(shown.primary_fields, spender_only, "the header replaces the Value and Token rows");

        let unresolved = simulation_details(generic, &simulation, &[]);
        assert_eq!(unresolved.header, None);
        assert_eq!(unresolved.primary_fields.len(), 3, "without a header the Value and Token rows stay");

        let approved = simulation_details(approval.clone(), &SimulationResult { header: None, ..simulation.clone() }, std::slice::from_ref(&asset));
        assert!(approved.header.is_some());
        assert_eq!(approved.primary_fields, spender_only, "an approval leads with its own header");

        assert_eq!(simulation_details(approval, &simulation, &[]).primary_fields.len(), 3);
    }

    #[test]
    fn test_submit_result_transaction_id_is_the_requested_transaction() {
        let transaction_id = |results: &[&str]| GemSubmitResult::new(&results.iter().map(|result| result.to_string()).collect::<Vec<_>>(), None).transaction_id;

        assert_eq!(transaction_id(&["approval", "swap"]), Some("swap".to_string()), "an approval Gem adds goes first, the requested transaction last");
        assert_eq!(transaction_id(&["signed"]), Some("signed".to_string()));
        assert_eq!(transaction_id(&[]), None);
    }

    #[test]
    fn test_only_an_enabled_confirm_button_shows_how_it_authenticates() {
        let icon = |kind, state| {
            GemConfirmButton {
                kind,
                state,
                icon: GemKeystoreAuthentication::None,
            }
            .authenticated(GemKeystoreAuthentication::Biometrics)
            .icon
        };

        assert_eq!(icon(GemConfirmButtonKind::Confirm, GemButtonState::Enabled), GemKeystoreAuthentication::Biometrics);
        assert_eq!(icon(GemConfirmButtonKind::Confirm, GemButtonState::Loading), GemKeystoreAuthentication::None);
        assert_eq!(icon(GemConfirmButtonKind::Retry, GemButtonState::Enabled), GemKeystoreAuthentication::None);
    }

    #[test]
    fn test_metadata_pairs_each_balance_with_its_own_price() {
        let now = DateTime::now();
        let metadata = GemConfirmMetadata {
            asset_balance: GemAssetBalance::zero(AssetId::from_chain(primitives::Chain::Solana)),
            fee_asset_balance: GemAssetBalance::zero(AssetId::from_chain(primitives::Chain::Bitcoin)),
            prices: vec![
                AssetPrice::new(AssetId::from_chain(primitives::Chain::Bitcoin), 2.0, 0.0, now),
                AssetPrice::new(AssetId::from_chain(primitives::Chain::Solana), 1.0, 0.0, now),
            ],
        };

        assert_eq!(metadata.asset_price().map(|price| price.price), Some(1.0));
        assert_eq!(metadata.fee_price().map(|price| price.price), Some(2.0));
        assert_eq!(metadata.price(AssetId::from_chain(primitives::Chain::Ethereum)), None);
    }

    #[test]
    fn test_the_fee_asset_picker_shows_only_with_another_asset_to_pick() {
        let shows = |assets: &[Asset]| {
            GemConfirmLoad {
                fee_assets: assets.iter().cloned().map(GemFeeAsset::mock).collect(),
                ..GemConfirmLoad::mock()
            }
            .shows_fee_assets()
        };

        assert!(!shows(&[]));
        assert!(!shows(&[Asset::mock_eth()]));
        assert!(shows(&[Asset::mock_eth(), Asset::mock_ethereum_usdc()]));
    }

    #[test]
    fn test_load_options_start_from_the_transfer_default_priority() {
        let transfer = GemTransferData::mock(primitives::TransactionInputType::Transfer { asset: Asset::mock_eth() });
        let options = GemConfirmLoadOptions::initial(&transfer);

        assert_eq!(options.fee_selection, GemConfirmFeeSelection::Priority { priority: transfer.default_fee_priority() });
        assert_eq!(options.fee_asset_id, None);
        assert_eq!(options.asset_id, None);
    }

    #[test]
    fn test_a_fee_asset_pick_that_changes_nothing_is_not_a_change() {
        let ethereum = AssetId::from_chain(primitives::Chain::Ethereum);
        let smartchain = AssetId::from_chain(primitives::Chain::SmartChain);
        let transfer = GemTransferData::mock(primitives::TransactionInputType::Transfer { asset: Asset::mock_eth() });
        let options = GemConfirmLoadOptions::initial(&transfer);

        assert_eq!(options.on_fee_asset(ethereum.clone(), Some(ethereum.clone())), options, "picking the fee asset already shown is not a change");
        assert_eq!(options.on_fee_asset(ethereum.clone(), None).fee_asset_id, Some(ethereum.clone()), "a pick made before anything has loaded is always a change");

        let selected = options.on_fee_asset(smartchain.clone(), Some(ethereum.clone()));
        assert_eq!(selected.fee_asset_id, Some(smartchain.clone()));
        assert_eq!(selected.on_fee_asset(smartchain, Some(ethereum)), selected, "a pending pick is compared against, not the fee asset the last load returned");
    }

    #[test]
    fn test_with_held_fee_asset() {
        let transfer = GemTransferData::mock(primitives::TransactionInputType::Transfer { asset: TEMPO_PATHUSD.clone() });
        let options = GemConfirmLoadOptions::initial(&transfer);
        let usdt0 = GemFeeAsset::mock(TEMPO_USDT0.clone());
        let pathusd = GemFeeAsset::mock(TEMPO_PATHUSD.clone());

        assert_eq!(options.with_held_fee_asset(&TEMPO_PATHUSD.id, &[usdt0.clone(), pathusd]), options, "a fee asset the wallet holds stays");
        assert_eq!(
            options.with_held_fee_asset(&TEMPO_PATHUSD.id, &[usdt0.clone()]).fee_asset_id,
            Some(TEMPO_USDT0.id.clone()),
            "an unheld fee asset starts the picker on a held one"
        );
        assert_eq!(options.with_held_fee_asset(&TEMPO_PATHUSD.id, &[]), options, "nothing held leaves the fee asset as loaded");

        let picked = options.on_fee_asset(TEMPO_BRIDGED_USDC.id.clone(), None);
        assert_eq!(picked.with_held_fee_asset(&TEMPO_PATHUSD.id, &[usdt0]), picked, "the user's pick wins");
    }

    #[test]
    fn test_a_payment_asset_pick_is_compared_against_the_pending_one() {
        let ethereum = Asset::mock_eth();
        let smartchain = AssetId::from_chain(primitives::Chain::SmartChain);
        let transfer = GemTransferData::mock(primitives::TransactionInputType::Transfer { asset: ethereum.clone() });
        let options = GemConfirmLoadOptions::initial(&transfer);

        assert_eq!(options.on_payment_asset(ethereum.id.clone(), &transfer), options, "paying with the asset already shown is not a change");

        let selected = options.on_payment_asset(smartchain.clone(), &transfer);
        assert_eq!(selected.asset_id, Some(smartchain.clone()));
        assert_eq!(selected.on_payment_asset(smartchain, &transfer), selected);
        assert_eq!(
            selected.on_payment_asset(ethereum.id.clone(), &transfer).asset_id,
            Some(ethereum.id),
            "going back to the original asset while the first load is still running is a change"
        );
    }

    #[test]
    fn test_a_payment_asset_on_another_network_starts_from_the_default_fee() {
        let ethereum = Asset::mock_eth();
        let transfer = GemTransferData::mock_payment(ethereum.clone(), primitives::PaymentInvoice::mock());
        let initial = GemConfirmLoadOptions::initial(&transfer);
        let usdc = Asset::mock_ethereum_usdc().id;
        let smartchain = AssetId::from_chain(primitives::Chain::SmartChain);
        let custom = GemConfirmFeeSelection::Custom {
            base_fee: Some(30_000_000_000u64.into()),
            rate: Some(2_000_000_000u64.into()),
        };
        let chosen = initial.on_fee_change(
            GemNetworkFeeChange {
                selection: Some(custom.clone()),
                fee_asset_id: Some(usdc.clone()),
            },
            None,
        );

        let same_network = chosen.on_payment_asset(usdc.clone(), &transfer);
        assert_eq!(same_network.fee_selection, custom);
        assert_eq!(same_network.fee_asset_id, Some(usdc));
        assert_eq!(chosen.on_payment_asset(smartchain.clone(), &transfer), GemConfirmLoadOptions { asset_id: Some(smartchain), ..initial });
    }

    #[test]
    fn test_a_transfer_that_still_owes_a_verification_reloads_the_same_asset() {
        let ethereum = Asset::mock_eth();
        let invoice = primitives::PaymentInvoice {
            verification: Some(primitives::PaymentVerification { url: "https://verify".to_string() }),
            ..primitives::PaymentInvoice::mock()
        };
        let transfer = GemTransferData::mock_payment(ethereum.clone(), invoice);
        let options = GemConfirmLoadOptions::initial(&transfer);

        assert_eq!(options.on_payment_asset(ethereum.id.clone(), &transfer).asset_id, Some(ethereum.id));
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
#[allow(clippy::large_enum_variant)]
pub enum GemConfirmRowContent {
    Row {
        row: GemListRow,
    },
    Recipient {
        row: GemAddressRow,
    },
    Details {
        details: GemConfirmDetails,
    },
    PaymentAsset {
        title: GemListRowTitle,
        symbol: String,
        link: GemConfirmRowLink,
        asset_ids: Vec<AssetId>,
    },
}
