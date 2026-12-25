use super::error::{GemConfirmError, GemConfirmErrorInfo, GemConfirmErrorSheet};
use super::rules::{ConfirmInput, approval_value_from, balance_change_rows};
use super::swap::ConfirmSwapQuote;
use crate::fee::GemCustomFeeSession;
use crate::formatted_number::GemFormattedNumber;
use crate::models::button::GemButtonState;
use crate::models::custom_types::{GemBigInt, GemBigUint};
use crate::models::list::{GemAddressRow, GemInfoTopic, GemListRow, GemListRowTitle};
use crate::models::transaction::GemFeeOptionItem;
use crate::services::amount::model::GemNumberFormat;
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
        if current.is_some_and(|current| !super::rules::asset_pick_needs_reload(&current, &picked, None)) {
            return self.clone();
        }
        Self { fee_asset_id: Some(picked), ..self.clone() }
    }

    pub(super) fn on_payment_asset(&self, picked: AssetId, transfer: &GemTransferData) -> GemConfirmLoadOptions {
        let current = self.asset_id.clone().unwrap_or_else(|| transfer.input_asset().id);
        if !super::rules::asset_pick_needs_reload(&current, &picked, transfer.verification().as_ref()) {
            return self.clone();
        }
        Self { asset_id: Some(picked), ..self.clone() }
    }
}

#[derive(Debug, Clone)]
pub struct GemConfirmData {
    pub input: GemConfirmInput,
    pub fee: TransactionFee,
    pub selected_priority: FeePriority,
    pub fee_selection: GemConfirmFeeSelection,
    pub fee_rates: Vec<FeeRate>,
    pub base_fee: Option<GemBigInt>,
    pub metadata: TransactionLoadMetadata,
    pub simulation: Option<SimulationResult>,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum GemSubmitResult {
    Signed { data: Vec<String>, message: Option<GemSubmitMessage> },
    Sent { hashes: Vec<String>, message: Option<GemSubmitMessage> },
}

#[uniffi::export]
impl GemSubmitResult {
    pub fn transaction_id(&self) -> Option<String> {
        match self {
            Self::Signed { data, .. } => data.last().cloned(),
            Self::Sent { hashes, .. } => hashes.last().cloned(),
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

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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
    pub balance: GemAssetBalance,
    pub price: Option<AssetPrice>,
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

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemConfirmLoad {
    pub transfer: GemTransferData,
    pub sender: Account,
    pub fee_asset: Asset,
    pub metadata: GemConfirmMetadata,
    pub fee_assets: Vec<GemFeeAsset>,
    pub simulation: GemConfirmSimulationState,
    pub address_name: Option<AddressName>,
    pub fee: Option<GemConfirmFee>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemConfirmFee {
    pub value: GemBigInt,
    pub formatted: GemFeeAmount,
    pub additional_fees: Vec<GemFeeOptionItem>,
    pub selected_priority: FeePriority,
    pub amount: GemTransferAmountResult,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemConfirmSimulationState {
    pub chain: Chain,
    pub warnings: Vec<GemListRow>,
    pub simulation: Option<GemConfirmSimulation>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemTransferAmountResult {
    Amount { amount: TransferAmount },
    Error { error: GemConfirmError },
}

#[derive(Debug, Clone)]
pub struct GemConfirmFeeLoad {
    pub fee_asset: Asset,
    pub metadata: GemConfirmMetadata,
    pub fee: GemConfirmFee,
    pub confirm_data: GemConfirmData,
    pub simulation: Option<GemConfirmSimulationState>,
}

#[derive(Debug, Clone)]
pub struct ConfirmState {
    pub load: GemConfirmLoad,
    pub confirm_data: Option<GemConfirmData>,
    pub swap: Option<ConfirmSwapQuote>,
}

impl ConfirmState {
    pub(super) fn fee_rate_rows(&self, currency: Currency) -> Option<GemFeeRateRows> {
        let price = self.load.metadata.fee_price().map(|price| price.price);
        Some(self.confirm_data.as_ref()?.fee_rate_rows(&self.load.fee_asset, price, currency))
    }

    pub(super) fn network_fee_screen(&self, currency: Currency, format: GemNumberFormat) -> GemNetworkFeeScreen {
        let load = &self.load;
        let rates = self.fee_rate_rows(currency.clone());
        let custom = rates.clone().filter(|rates| rates.rows.iter().any(|row| row.kind == GemFeeRateKind::Custom)).map(|rates| {
            GemCustomFeeSession::new(
                load.fee_asset.clone(),
                format,
                rates,
                load.fee.as_ref().map(|fee| fee.value.clone()),
                load.metadata.fee_price().map(|price| price.price),
                currency.clone(),
                self.confirm_data.as_ref().map(|data| &data.fee_selection),
            )
        });
        GemNetworkFeeScreen {
            fee: load.fee.as_ref().map(|fee| fee.formatted.clone()),
            additional_fees: load.fee.as_ref().map(|fee| fee.additional_fees.clone()).unwrap_or_default(),
            rates,
            fee_asset: load.shows_fee_assets().then(|| GemFeeAsset {
                asset: load.fee_asset.clone(),
                balance: load.metadata.fee_asset_balance.clone(),
                price: load.metadata.fee_price(),
                row: load.fee_asset_row(currency),
            }),
            fee_assets: load.fee_assets.clone(),
            custom,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemNetworkFeeScreen {
    pub fee: Option<GemFeeAmount>,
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
        let rows = rates.rows.iter().map(|row| GemFeeRateRow { is_selected: row.kind == picked, ..row.clone() }).collect();
        Self {
            fee: amount.or_else(|| self.fee.clone()),
            rates: Some(GemFeeRateRows { rows, ..rates.clone() }),
            ..self.clone()
        }
    }

    fn with_fee_asset(&self, asset_id: &AssetId) -> Self {
        if self.fee_asset.as_ref().is_some_and(|current| current.asset.id == *asset_id) {
            return self.clone();
        }
        let Some(picked) = self.fee_assets.iter().find(|fee_asset| fee_asset.asset.id == *asset_id) else {
            return self.clone();
        };
        Self {
            fee: None,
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

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemConfirmSimulation {
    pub primary_fields: Vec<GemListRow>,
    pub secondary_fields: Vec<GemListRow>,
    pub header: Option<GemSimulationValue>,
    pub balance_changes: Vec<GemListRow>,
    pub has_critical_warning: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum GemConfirmPhase {
    Loading,
    Ready,
    Confirming,
    Failed,
    Sent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemConfirmStage {
    Load,
    Execute,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemConfirmFailure {
    pub stage: GemConfirmStage,
    pub error: GemConfirmError,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemConfirmScreen {
    pub phase: GemConfirmPhase,
    pub has_critical_warning: bool,
    pub failure: Option<GemConfirmFailure>,
    #[uniffi(default = true)]
    pub has_fee: bool,
    #[uniffi(default = None)]
    pub shown_sheet: Option<GemConfirmErrorSheet>,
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
        let fee_asset_ids: Vec<AssetId> = self.fee_assets.iter().map(|fee_asset| fee_asset.asset.id.clone()).collect();
        super::rules::shows_fee_assets(&fee_asset_ids, Some(&self.fee_asset.id))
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
    Error { error: GemConfirmError },
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
#[allow(clippy::large_enum_variant)]
pub enum GemConfirmDetails {
    Swap { details: GemSwapDetails },
    Perpetual { details: GemPerpetualConfirmDetails },
    PerpetualModify { row: GemListRow },
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemConfirmViewState {
    pub button: GemConfirmButton,
    pub fee_row: GemConfirmFeeRow,
    pub details: Option<GemConfirmDetails>,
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
        let sent = GemSubmitResult::Sent {
            hashes: vec!["approval".to_string(), "swap".to_string()],
            message: None,
        };
        let signed = GemSubmitResult::Signed {
            data: vec!["signed".to_string()],
            message: None,
        };

        assert_eq!(sent.transaction_id(), Some("swap".to_string()), "an approval Gem adds goes first, the requested transaction last");
        assert_eq!(signed.transaction_id(), Some("signed".to_string()));
        assert_eq!(GemSubmitResult::Sent { hashes: vec![], message: None }.transaction_id(), None);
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
    fn test_the_network_fee_screen_opens_a_custom_field_only_where_a_custom_row_is_offered() {
        let format = GemNumberFormat { decimal_separator: ".".to_string() };
        let fee = GemConfirmFee::mock(GemTransferAmountResult::mock());
        let state = |chain: primitives::Chain, fee_selection: GemConfirmFeeSelection| ConfirmState {
            load: GemConfirmLoad {
                fee_asset: Asset::from_chain(chain),
                fee: Some(fee.clone()),
                ..GemConfirmLoad::mock()
            },
            confirm_data: Some(GemConfirmData {
                fee_rates: vec![FeeRate::mock(FeePriority::Normal, 10), FeeRate::mock(FeePriority::Fast, 25)],
                fee_selection,
                ..GemConfirmData::mock(chain, primitives::TransactionInputType::Transfer { asset: Asset::from_chain(chain) })
            }),
            swap: None,
        };

        let picked = state(
            primitives::Chain::Bitcoin,
            GemConfirmFeeSelection::Custom {
                base_fee: None,
                rate: Some(num_bigint::BigInt::from(25)),
            },
        )
        .network_fee_screen(Currency::USD, format.clone());
        assert_eq!(picked.fee, Some(fee.formatted.clone()));
        assert_eq!(picked.custom.map(|custom| custom.rate.input), Some("2.5".to_string()), "a picked custom rate reopens in the field");

        let preset = state(primitives::Chain::Solana, GemConfirmFeeSelection::Priority { priority: FeePriority::Normal }).network_fee_screen(Currency::USD, format);
        assert!(preset.rates.is_some());
        assert!(preset.custom.is_none(), "no custom row, no custom field");
        assert!(preset.fee_asset.is_none(), "one fee asset is nothing to pick");
    }

    #[test]
    fn test_a_fee_change_shows_on_the_screen_before_it_is_saved() {
        let priority = |priority| GemNetworkFeeChange::selection(GemConfirmFeeSelection::Priority { priority });
        let confirm_data = GemConfirmData::mock(primitives::Chain::Tempo, primitives::TransactionInputType::Transfer { asset: TEMPO_USDT0.clone() });
        let screen = ConfirmState {
            load: GemConfirmLoad {
                fee_asset: TEMPO_USDT0.clone(),
                fee_assets: vec![GemFeeAsset::mock(TEMPO_USDT0.clone()), GemFeeAsset::mock(TEMPO_PATHUSD.clone())],
                fee: Some(GemConfirmFee::mock(GemTransferAmountResult::mock())),
                ..GemConfirmLoad::mock()
            },
            confirm_data: Some(GemConfirmData {
                fee_rates: vec![FeeRate::mock(FeePriority::Normal, 10), FeeRate::mock(FeePriority::Fast, 25)],
                fee: TransactionFee {
                    fee: num_bigint::BigInt::from(1_000_000),
                    ..confirm_data.fee.clone()
                },
                ..confirm_data
            }),
            swap: None,
        }
        .network_fee_screen(Currency::USD, GemNumberFormat { decimal_separator: ".".to_string() });
        let selected = |screen: &GemNetworkFeeScreen| screen.rates.iter().flat_map(|rates| &rates.rows).filter(|row| row.is_selected).map(|row| row.kind).collect::<Vec<_>>();

        assert_eq!(screen.with_change(GemNetworkFeeChange::default()), screen);

        let fast = screen.with_change(priority(FeePriority::Fast));
        assert_eq!(selected(&fast), vec![GemFeeRateKind::Priority { priority: FeePriority::Fast }]);
        assert_eq!(fast.fee, fast.rates.as_ref().and_then(|rates| rates.rows[1].amount.clone()), "the fee row follows the picked speed");
        assert_ne!(fast.fee, fast.with_change(priority(FeePriority::Normal)).fee);

        let pathusd = screen.with_change(GemNetworkFeeChange::fee_asset(&TEMPO_PATHUSD.id));
        assert_eq!(pathusd.fee_asset.as_ref().map(|fee_asset| &fee_asset.asset.id), Some(&TEMPO_PATHUSD.id));
        assert_eq!((pathusd.fee, pathusd.rates, pathusd.custom), (None, None, None), "amounts priced in the old fee token are not shown for the new one");
        assert_eq!(screen.with_change(GemNetworkFeeChange::fee_asset(&TEMPO_USDT0.id)), screen, "the fee token already shown changes nothing");
        assert_eq!(screen.with_change(GemNetworkFeeChange::fee_asset(&TEMPO_BRIDGED_USDC.id)), screen, "a token that is not offered cannot be picked");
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
    fn test_a_transfer_that_still_owes_a_verification_reloads_the_same_asset() {
        let ethereum = Asset::mock_eth();
        let invoice = primitives::PaymentInvoice {
            verification: Some(primitives::PaymentVerification { url: "https://verify".to_string() }),
            ..primitives::PaymentInvoice::mock()
        };
        let transfer = GemTransferData::mock(primitives::TransactionInputType::Payment {
            asset: ethereum.clone(),
            invoice,
            extra: primitives::TransferDataExtra::mock(),
        });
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
    Details,
    PaymentAsset {
        title: GemListRowTitle,
        symbol: String,
        link: GemConfirmRowLink,
        asset_ids: Vec<AssetId>,
    },
}
