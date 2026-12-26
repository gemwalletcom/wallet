use primitives::perpetual::PerpetualData;
use primitives::{Asset, AssetData, AssetId, AssetProperties, AssetType, BalanceMetadata, Banner, BlockExplorerLink, Chain, Currency, NFTData, RecentActivityType, Wallet, WalletType};

use crate::config::image::GemImage;
use crate::formatted_number::{GemFormattedNumber, GemValueTone};
use crate::models::custom_types::GemBigInt;
use crate::models::list::{GemListRow, GemListSectionTitle, GemRowAction};
use crate::models::state::GemListPhase;
use crate::services::balance::GemAssetBalanceRow;
use crate::services::banner::GemAssetBanner;
use crate::services::empty_state::GemEmptyState;
use crate::services::localization::GemLocalizedText;
use crate::services::nft::model::GemNftEntry;
use crate::services::perpetual::model::GemPerpetualMarketItem;
use crate::services::price_alert::rules::GemPriceAlertToggle;
use crate::services::search::GemSearchScope;
use crate::services::swap::GemSwapPairSuggestion;
use strum::{EnumIter, IntoEnumIterator};
use swapper::AssetList as SwapAssetList;

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter)]
pub enum AssetList {
    Buy,
    Sell,
    Swap,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemAssetNetworkDestination {
    Asset { asset: Asset },
    Assets { chain: Chain },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetAction {
    Open,
    Send,
    Receive,
    Buy,
    Sell,
    SwapPay,
    SwapReceive,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum GemSelectAssetType {
    Send,
    Receive,
    ReceiveCollection,
    Buy,
    SwapPay,
    SwapReceive { pay_asset_id: Option<AssetId> },
    Payment { asset_ids: Vec<AssetId> },
    Manage,
    PriceAlert,
    Deposit,
    Withdraw,
    WalletSearch,
    WalletSearchResults,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemSelectRowAction {
    Navigate,
    Toggle,
    Select,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemSelectAssetScope {
    Wallet,
    AllAssets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetTitleStyle {
    Asset,
    CanonicalAsset,
    Network,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetSubtitleStyle {
    Network,
    Price,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetTrailingStyle {
    Balance,
    Toggle,
    Copy,
    None,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemAssetText {
    pub asset: Asset,
    pub icon: super::icon::GemAssetIcon,
    pub title: String,
    pub subtitle_symbol: Option<String>,
    pub network_name: String,
    pub network_full_name: String,
}

#[uniffi::export]
pub fn asset_text(asset: Asset) -> GemAssetText {
    super::rules::asset_text(&asset)
}

#[uniffi::export]
pub fn fee_asset_id(asset_id: AssetId) -> AssetId {
    asset_id.fee_asset_id()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemAssetRowText {
    pub title: String,
    pub symbol: Option<String>,
    pub network: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetBalanceScope {
    Total,
    Available,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemRowText {
    pub text: GemLocalizedText,
    pub tone: GemValueTone,
}

impl GemRowText {
    pub fn number(number: GemFormattedNumber) -> Self {
        Self {
            tone: number.tone,
            text: GemLocalizedText::Number { number },
        }
    }

    pub fn neutral(text: GemLocalizedText) -> Self {
        Self { text, tone: GemValueTone::Neutral }
    }

    pub fn neutral_number(number: GemFormattedNumber) -> Self {
        Self::neutral(GemLocalizedText::Number { number })
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
#[allow(clippy::large_enum_variant)]
pub enum GemAssetItemTrailing {
    Value { value: GemRowText, extra: Option<GemRowText> },
    Toggle { is_on: bool },
    Copy,
    None,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemAssetItemRow {
    pub icon: super::icon::GemAssetIcon,
    pub title: String,
    pub title_extra: Option<String>,
    pub subtitle: Option<GemRowText>,
    pub subtitle_extra: Option<GemRowText>,
    pub trailing: GemAssetItemTrailing,
    pub masks_balance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GemPriceRow {
    pub price: Option<GemFormattedNumber>,
    pub change: Option<GemFormattedNumber>,
}

#[uniffi::export]
pub fn asset_list_row(data: AssetData, currency: Currency, scope: GemAssetBalanceScope, style: GemAssetRowStyle) -> GemAssetItemRow {
    super::rules::asset_list_row(&data, &currency, scope, style)
}

#[uniffi::export]
pub fn asset_list_rows(assets: Vec<AssetData>, currency: Currency, style: GemAssetRowStyle) -> Vec<GemAssetItemRow> {
    assets.iter().map(|data| super::rules::asset_list_row(data, &currency, GemAssetBalanceScope::Total, style)).collect()
}

#[uniffi::export]
pub fn wallet_asset_rows(assets: Vec<AssetData>, currency: Currency) -> Vec<GemAssetItemRow> {
    asset_list_rows(assets, currency, super::rules::wallet_asset_row_style())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct GemAssetRowStyle {
    pub title: GemAssetTitleStyle,
    pub shows_symbol: bool,
    pub subtitle: GemAssetSubtitleStyle,
    pub trailing: GemAssetTrailingStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemSelectAssetTitle {
    Send,
    PayWith,
    Receive,
    ReceiveCollection,
    Buy,
    SwapPay,
    SwapReceive,
    ManageTokenList,
    SelectAsset,
    Deposit,
    Withdraw,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemSelectAssetSection {
    Assets,
    Networks,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemSelectAssetFlow {
    pub title: GemSelectAssetTitle,
    pub assets_section: GemSelectAssetSection,
    pub row_style: GemAssetRowStyle,
    pub row_action: GemSelectRowAction,
    pub action: Option<GemAssetAction>,
    pub scope: GemSelectAssetScope,
    pub filters: Vec<GemAssetFilter>,
    pub network_search: bool,
    pub chain_filter: bool,
    pub recents: bool,
    pub popular_section: bool,
    pub balance_filter: bool,
    pub add_custom_token: bool,
    pub display_asset: Option<Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetSearchStep {
    Idle,
    Search { query: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemSelectAssetState {
    Idle,
    Loading,
    Empty,
}

#[uniffi::export]
impl GemSelectAssetFlow {
    pub fn shows_recents(&self, is_searching: bool, has_recents: bool) -> bool {
        self.recents && !is_searching && has_recents
    }

    pub fn recent_activity_types(&self) -> Vec<RecentActivityType> {
        match (self.recents, self.action) {
            (true, Some(action)) => action.recent_activity_types(),
            _ => Vec::new(),
        }
    }

    pub fn search_step(&self, query: String) -> GemAssetSearchStep {
        let query = query.trim();
        match self.network_search && !query.is_empty() {
            true => GemAssetSearchStep::Search { query: query.to_string() },
            false => GemAssetSearchStep::Idle,
        }
    }

    pub fn view(&self, asset_ids: Vec<AssetId>, pinned_asset_ids: Vec<AssetId>, is_searching: bool) -> GemSelectAssetView {
        let sections = super::rules::asset_sections(asset_ids, pinned_asset_ids, self.popular_section, super::rules::popular_asset_ids()).sections();
        let state = match (!sections.is_empty(), is_searching) {
            (true, _) => GemSelectAssetState::Idle,
            (false, true) => GemSelectAssetState::Loading,
            (false, false) => GemSelectAssetState::Empty,
        };
        GemSelectAssetView { sections, state }
    }
}

impl GemSelectAssetFlow {
    pub fn shows_add_token(&self, supports_tokens: bool, has_chains: bool) -> bool {
        self.add_custom_token && supports_tokens && has_chains
    }

    pub fn shows_chain_filter(&self, is_multicoin: bool, has_chains: bool) -> bool {
        self.chain_filter && is_multicoin && has_chains
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemSelectAssetWalletFlow {
    pub flow: GemSelectAssetFlow,
    pub chains: Vec<Chain>,
    pub shows_add_token: bool,
    pub shows_chain_filter: bool,
    pub empty_state: GemEmptyState,
}

#[uniffi::export]
impl GemSelectAssetType {
    pub fn flow(&self) -> GemSelectAssetFlow {
        super::rules::select_asset_flow(self.clone(), None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetFilter {
    Enabled,
    Buyable,
    Sellable,
    Swappable,
    HasBalance,
    HasAvailableBalance,
    ChainsOrAssetIds { chains: Vec<Chain>, asset_ids: Vec<AssetId> },
    Chains { chains: Vec<Chain> },
}

impl GemAssetFilter {
    pub fn asset_ids(asset_ids: Vec<AssetId>) -> Self {
        Self::ChainsOrAssetIds { chains: Vec::new(), asset_ids }
    }
}

impl From<SwapAssetList> for GemAssetFilter {
    fn from(assets: SwapAssetList) -> Self {
        Self::ChainsOrAssetIds {
            chains: assets.chains,
            asset_ids: assets.asset_ids,
        }
    }
}

#[uniffi::export]
impl GemAssetAction {
    pub fn recent_activity_types(&self) -> Vec<RecentActivityType> {
        match self {
            Self::SwapPay | Self::SwapReceive => vec![RecentActivityType::SwapSelect, RecentActivityType::Swap],
            Self::Open | Self::Send | Self::Receive | Self::Buy | Self::Sell => RecentActivityType::iter().collect(),
        }
    }
}

impl GemAssetAction {
    pub fn filters(&self) -> Vec<GemAssetFilter> {
        match self {
            Self::Open => Vec::new(),
            Self::Send => vec![GemAssetFilter::Enabled, GemAssetFilter::HasBalance],
            Self::Receive => vec![GemAssetFilter::Enabled],
            Self::Buy => vec![GemAssetFilter::Enabled, GemAssetFilter::Buyable],
            Self::Sell => vec![GemAssetFilter::Enabled, GemAssetFilter::Sellable],
            Self::SwapPay => vec![GemAssetFilter::Enabled, GemAssetFilter::Swappable, GemAssetFilter::HasAvailableBalance],
            Self::SwapReceive => vec![GemAssetFilter::Enabled, GemAssetFilter::Swappable],
        }
    }

    pub fn is_offered(&self, wallet_type: WalletType, properties: &AssetProperties) -> bool {
        let can_act = wallet_type.can_sign();
        match self {
            Self::Open => true,
            Self::Send | Self::Receive => can_act,
            Self::Buy => can_act && properties.is_buyable,
            Self::Sell => can_act && properties.is_sellable,
            Self::SwapPay | Self::SwapReceive => can_act && properties.is_swapable,
        }
    }

    pub fn recent_activity_type(&self, asset: &Asset) -> Option<RecentActivityType> {
        match self {
            Self::Open => Some(match asset.asset_type {
                AssetType::PERPETUAL => RecentActivityType::Perpetual,
                _ => RecentActivityType::Search,
            }),
            Self::Send => None,
            Self::Receive => Some(RecentActivityType::Receive),
            Self::Buy => Some(RecentActivityType::FiatBuy),
            Self::Sell => Some(RecentActivityType::FiatSell),
            Self::SwapPay | Self::SwapReceive => Some(RecentActivityType::SwapSelect),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Asset, AssetId, AssetType, GemAssetAction, GemAssetFilter, GemAssetSearchStep, GemAssetSectionKind, GemImage, GemSearchListRow, GemSelectAssetState, GemSelectAssetType, RecentActivityType};
    use primitives::Chain;

    #[test]
    fn test_a_list_row_shows_its_asset_count_and_list_image() {
        let list = primitives::AssetList {
            id: "trending".to_string(),
            name: "Trending".to_string(),
            count: 12,
        };
        let row = GemSearchListRow::new(list.clone());

        assert_eq!(row.list, list);
        assert_eq!(row.subtitle, "12");
        assert_eq!(row.image_url, GemImage::AssetList { list_id: "trending".to_string() }.url());
    }

    #[test]
    fn test_a_search_runs_only_on_a_trimmed_query_a_network_flow_accepts() {
        let network = GemSelectAssetType::Buy.flow();
        assert!(network.network_search);
        assert_eq!(network.search_step("  btc ".to_string()), GemAssetSearchStep::Search { query: "btc".to_string() });
        assert_eq!(network.search_step("   ".to_string()), GemAssetSearchStep::Idle);
        assert_eq!(network.search_step(String::new()), GemAssetSearchStep::Idle);

        let local = GemSelectAssetType::Deposit.flow();
        assert!(!local.network_search);
        assert_eq!(local.search_step("btc".to_string()), GemAssetSearchStep::Idle);
    }

    #[test]
    fn test_the_list_reads_as_loading_only_while_a_search_finds_nothing() {
        let flow = GemSelectAssetType::Buy.flow();
        let listed = vec![Chain::Tron.as_asset_id(), Chain::Cosmos.as_asset_id()];
        assert_eq!(flow.view(listed.clone(), vec![], true).state, GemSelectAssetState::Idle);
        assert_eq!(flow.view(listed, vec![], false).state, GemSelectAssetState::Idle);
        assert_eq!(flow.view(vec![], vec![], true).state, GemSelectAssetState::Loading);
        assert_eq!(flow.view(vec![], vec![], false).state, GemSelectAssetState::Empty);
    }

    #[test]
    fn test_a_result_of_only_popular_or_pinned_rows_is_a_list() {
        let flow = GemSelectAssetType::Buy.flow();
        let popular = flow.view(vec![Chain::Bitcoin.as_asset_id()], vec![], false);
        let pinned = flow.view(vec![Chain::Tron.as_asset_id()], vec![Chain::Tron.as_asset_id()], true);

        assert_eq!(popular.state, GemSelectAssetState::Idle);
        assert_eq!(popular.sections.iter().map(|section| section.kind).collect::<Vec<_>>(), vec![GemAssetSectionKind::Popular]);
        assert_eq!(pinned.state, GemSelectAssetState::Idle);
        assert_eq!(pinned.sections.iter().map(|section| section.kind).collect::<Vec<_>>(), vec![GemAssetSectionKind::Pinned]);
    }

    #[test]
    fn test_a_flow_without_a_popular_section_lists_popular_assets_with_the_rest() {
        let flow = GemSelectAssetType::Send.flow();
        let view = flow.view(vec![Chain::Bitcoin.as_asset_id()], Vec::<AssetId>::new(), false);

        assert_eq!(view.sections.iter().map(|section| section.kind).collect::<Vec<_>>(), vec![GemAssetSectionKind::Assets]);
    }

    #[test]
    fn test_every_recorded_recent_type_is_shown_by_the_same_action() {
        let asset = Asset::from_chain(Chain::Ethereum);
        let perpetual = Asset {
            asset_type: AssetType::PERPETUAL,
            ..Asset::from_chain(Chain::HyperCore)
        };
        let actions = [
            GemAssetAction::Open,
            GemAssetAction::Send,
            GemAssetAction::Receive,
            GemAssetAction::Buy,
            GemAssetAction::Sell,
            GemAssetAction::SwapPay,
            GemAssetAction::SwapReceive,
        ];
        for action in actions {
            for asset in [&asset, &perpetual] {
                if let Some(recorded) = action.recent_activity_type(asset) {
                    assert!(action.recent_activity_types().contains(&recorded), "{action:?}");
                }
            }
        }
        assert_eq!(GemAssetAction::Send.recent_activity_type(&asset), None);
        assert_eq!(GemAssetAction::Open.recent_activity_type(&perpetual), Some(RecentActivityType::Perpetual));
        assert_eq!(GemAssetAction::Open.recent_activity_type(&asset), Some(RecentActivityType::Search));
        assert!(!GemAssetAction::SwapPay.recent_activity_types().contains(&RecentActivityType::Receive));
    }

    #[test]
    fn test_a_flow_reads_recents_only_of_the_types_its_action_records() {
        assert_eq!(GemSelectAssetType::SwapPay.flow().recent_activity_types(), vec![RecentActivityType::SwapSelect, RecentActivityType::Swap]);
        assert_eq!(GemSelectAssetType::WalletSearch.flow().recent_activity_types(), GemAssetAction::Open.recent_activity_types());
        assert!(GemSelectAssetType::Manage.flow().recent_activity_types().is_empty(), "a flow without recents reads none");
        assert!(GemSelectAssetType::WalletSearchResults.flow().recent_activity_types().is_empty(), "an action alone does not show recents");
    }

    #[test]
    fn test_action_filters_gate_on_the_balance_each_action_can_spend() {
        assert_eq!(GemAssetAction::Send.filters(), vec![GemAssetFilter::Enabled, GemAssetFilter::HasBalance]);
        assert_eq!(GemAssetAction::SwapPay.filters(), vec![GemAssetFilter::Enabled, GemAssetFilter::Swappable, GemAssetFilter::HasAvailableBalance]);
        assert_eq!(GemAssetAction::SwapReceive.filters(), vec![GemAssetFilter::Enabled, GemAssetFilter::Swappable]);
        assert_eq!(GemAssetAction::Buy.filters(), vec![GemAssetFilter::Enabled, GemAssetFilter::Buyable]);
        assert_eq!(GemAssetAction::Sell.filters(), vec![GemAssetFilter::Enabled, GemAssetFilter::Sellable]);
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemWalletSearchLimits {
    pub window: usize,
    pub results: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GemAssetSectionIds {
    pub pinned: Vec<AssetId>,
    pub popular: Vec<AssetId>,
    pub assets: Vec<AssetId>,
}

impl GemAssetSectionIds {
    pub fn sections(self) -> Vec<GemAssetSection> {
        [(GemAssetSectionKind::Popular, self.popular), (GemAssetSectionKind::Pinned, self.pinned), (GemAssetSectionKind::Assets, self.assets)]
            .into_iter()
            .filter(|(_, asset_ids)| !asset_ids.is_empty())
            .map(|(kind, asset_ids)| GemAssetSection { kind, asset_ids })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetSectionKind {
    Popular,
    Pinned,
    Assets,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GemAssetSection {
    pub kind: GemAssetSectionKind,
    pub asset_ids: Vec<AssetId>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GemSelectAssetView {
    pub sections: Vec<GemAssetSection>,
    pub state: GemSelectAssetState,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemNetworkAssetSections {
    pub shows_pinned: bool,
    pub shows_unpinned: bool,
    pub shows_hidden: bool,
    pub phase: GemListPhase,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemNetworkAssetIds {
    pub pinned: Vec<AssetId>,
    pub unpinned: Vec<AssetId>,
    pub hidden: Vec<AssetId>,
    pub sections: GemNetworkAssetSections,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemFeeAmount {
    pub amount: GemFormattedNumber,
    pub fiat: Option<GemFormattedNumber>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemFeeText {
    pub value: GemFormattedNumber,
    pub extra: Option<GemLocalizedText>,
}

impl GemFeeAmount {
    pub fn text(&self) -> GemFeeText {
        GemFeeText {
            value: self.fiat.clone().unwrap_or_else(|| self.amount.clone()),
            extra: None,
        }
    }

    pub fn text_with_amount(&self) -> GemFeeText {
        GemFeeText {
            value: self.amount.clone(),
            extra: self.fiat.clone().map(|number| GemLocalizedText::Number { number }),
        }
    }

    pub fn text_with_symbol(&self, symbol: &str) -> GemFeeText {
        GemFeeText {
            extra: self.fiat.is_some().then(|| GemLocalizedText::Text { text: symbol.to_string() }),
            ..self.text()
        }
    }
}

#[uniffi::export]
pub fn fee_amount(asset: Asset, value: GemBigInt, price: Option<f64>, currency: Currency) -> GemFeeAmount {
    super::rules::fee_amount(&asset, &value, price, currency)
}

#[uniffi::export]
pub fn network_asset_sections(active: Vec<AssetId>, pinned: Vec<AssetId>, hidden: Vec<AssetId>) -> GemNetworkAssetIds {
    super::rules::network_asset_sections(active, &pinned, hidden)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemHeaderButtonKind {
    Send,
    Receive,
    Buy,
    Swap,
    Deposit,
    Withdraw,
    More,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WalletSearchCounts {
    pub recents: usize,
    pub pinned_assets: usize,
    pub assets: usize,
    pub pinned_perpetuals: usize,
    pub perpetuals: usize,
    pub lists: usize,
    pub nfts: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct GemWalletSearchState {
    pub phase: GemSelectAssetState,
    pub shows_recents: bool,
    pub shows_pinned: bool,
    pub shows_assets: bool,
    pub shows_pinned_perpetuals: bool,
    pub shows_perpetuals: bool,
    pub shows_lists: bool,
    pub shows_nfts: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemWalletSearchInput {
    pub wallet: Wallet,
    pub query: String,
    pub is_loading: bool,
    pub recents: usize,
    pub asset_ids: Vec<AssetId>,
    pub pinned_asset_ids: Vec<AssetId>,
    pub perpetuals: Vec<PerpetualData>,
    pub lists: Vec<primitives::AssetList>,
    pub collections: Vec<NFTData>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemWalletSearchView {
    pub state: GemWalletSearchState,
    pub pinned_asset_ids: Vec<AssetId>,
    pub asset_ids: Vec<AssetId>,
    pub has_more_assets: bool,
    pub pinned_perpetuals: Vec<GemPerpetualMarketItem>,
    pub perpetuals: Vec<GemPerpetualMarketItem>,
    pub has_more_perpetuals: bool,
    pub lists: Vec<GemSearchListRow>,
    pub nfts: Vec<GemNftEntry>,
    pub has_more_nfts: bool,
    pub empty_state: GemEmptyState,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemWalletSearchResultsInput {
    pub wallet: Wallet,
    pub scope: GemSearchScope,
    pub is_loading: bool,
    pub asset_ids: Vec<AssetId>,
    pub pinned_asset_ids: Vec<AssetId>,
    pub perpetuals: Vec<PerpetualData>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemWalletSearchResultsView {
    pub state: GemWalletSearchState,
    pub pinned_asset_ids: Vec<AssetId>,
    pub asset_ids: Vec<AssetId>,
    pub perpetuals: Vec<GemPerpetualMarketItem>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemSearchListRow {
    pub list: primitives::AssetList,
    pub subtitle: String,
    pub image_url: String,
}

impl GemSearchListRow {
    pub fn new(list: primitives::AssetList) -> Self {
        Self {
            subtitle: list.count.to_string(),
            image_url: GemImage::AssetList { list_id: list.id.clone() }.url(),
            list,
        }
    }
}

#[uniffi::export]
pub fn search_list_rows(lists: Vec<primitives::AssetList>) -> Vec<GemSearchListRow> {
    lists.into_iter().map(GemSearchListRow::new).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetMenuAction {
    Pin { is_pinned: bool },
    Hide,
    AddToWallet,
    CopyAddress { address: String },
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GemAssetMenuInput {
    pub is_pinned: bool,
    pub is_balance_enabled: bool,
    pub address: String,
    pub offers_hide: bool,
    pub offers_add_to_wallet: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemAssetMenuIcon {
    Pin,
    Unpin,
    Hide,
    AddToWallet,
    Copy,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GemAssetMenuRow {
    pub action: GemAssetMenuAction,
    pub icon: GemAssetMenuIcon,
}

#[uniffi::export]
pub fn asset_menu_rows(input: GemAssetMenuInput) -> Vec<GemAssetMenuRow> {
    super::rules::menu_rows(&input)
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemHeaderButtonAction {
    Send { asset_id: Option<AssetId> },
    Receive { asset_id: Option<AssetId> },
    Buy { asset_id: Option<AssetId> },
    Swap { pay_asset_id: Option<AssetId>, receive_asset_id: Option<AssetId> },
    Deposit,
    Withdraw { asset: Asset },
    SendCollectible,
    CollectibleMenu,
}

impl GemHeaderButtonAction {
    fn kind(&self) -> GemHeaderButtonKind {
        match self {
            Self::Send { .. } | Self::SendCollectible => GemHeaderButtonKind::Send,
            Self::Receive { .. } => GemHeaderButtonKind::Receive,
            Self::Buy { .. } => GemHeaderButtonKind::Buy,
            Self::Swap { .. } => GemHeaderButtonKind::Swap,
            Self::Deposit => GemHeaderButtonKind::Deposit,
            Self::Withdraw { .. } => GemHeaderButtonKind::Withdraw,
            Self::CollectibleMenu => GemHeaderButtonKind::More,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemHeaderButton {
    pub kind: GemHeaderButtonKind,
    pub action: GemHeaderButtonAction,
    pub is_enabled: bool,
}

impl GemHeaderButton {
    pub fn new(action: GemHeaderButtonAction, is_enabled: bool) -> Self {
        Self { kind: action.kind(), action, is_enabled }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemHeaderActions {
    WatchOnly,
    Buttons { buttons: Vec<GemHeaderButton> },
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemValueHeaderIcon {
    Asset { icon: super::icon::GemAssetIcon },
    Image { url: String, placeholder: Option<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemValueHeaderSubtitleIcon {
    Chart,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemValueHeader {
    pub icon: Option<GemValueHeaderIcon>,
    pub title: GemLocalizedText,
    pub subtitle: Option<GemRowText>,
    pub subtitle_icon: Option<GemValueHeaderSubtitleIcon>,
    pub actions: Option<GemHeaderActions>,
}

impl GemValueHeader {
    pub fn asset(icon: super::icon::GemAssetIcon, title: GemLocalizedText, subtitle: Option<GemRowText>) -> Self {
        Self {
            icon: Some(GemValueHeaderIcon::Asset { icon }),
            title,
            subtitle,
            subtitle_icon: None,
            actions: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemAssetDetailsState {
    pub is_view_only: bool,
    pub shows_banners: bool,
    pub price_alert: Option<GemPriceAlertToggle>,
    pub empty_state: GemEmptyState,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemAssetDetailRow {
    Balance { row: GemAssetBalanceRow, action: Option<GemRowAction> },
    Row { row: GemListRow, action: Option<GemRowAction> },
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemAssetDetailSection {
    pub title: GemListSectionTitle,
    pub rows: Vec<GemAssetDetailRow>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemAssetDetailsInput {
    pub wallet: Wallet,
    pub asset_data: AssetData,
    pub currency: Currency,
    pub banners: Vec<Banner>,
    pub fee_balance_metadata: Option<BalanceMetadata>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemAssetOption {
    ViewAddress { link: BlockExplorerLink },
    ViewToken { link: BlockExplorerLink },
    Share,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemAssetDetails {
    pub state: GemAssetDetailsState,
    pub header: GemValueHeader,
    pub banner: Option<GemAssetBanner>,
    pub sections: Vec<GemAssetDetailSection>,
    pub title: String,
    pub options: Vec<GemAssetOption>,
    pub network_destination: Option<GemAssetNetworkDestination>,
    pub share_url: String,
    pub swap_pair: GemSwapPairSuggestion,
}
