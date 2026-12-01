use std::collections::{HashMap, HashSet};

use primitives::known_assets::HYPERCORE_PERPETUAL_USDC;
use primitives::{
    Asset, AssetBasic, AssetData, AssetId, AssetMetaData, AssetPrice, AssetProperties, AssetRank, AssetScore, AssetSubtype, BalanceMetadata, BannerEvent, BlockExplorerLink, Chain, ChainAsset, ConfigVersions, Currency, PerpetualAccountMode,
    PerpetualProvider, PriceAlert, VerificationStatus, Wallet, WalletType,
};

use super::model::{
    AssetList, GemAssetAction, GemAssetBalanceScope, GemAssetDetailRow, GemAssetDetailSection, GemAssetDetailsState, GemAssetFilter, GemAssetItemRow, GemAssetItemTrailing, GemAssetMenuAction, GemAssetMenuIcon, GemAssetMenuInput,
    GemAssetMenuRow, GemAssetNetworkDestination, GemAssetOption, GemAssetRowStyle, GemAssetRowText, GemAssetSectionIds, GemAssetSubtitleStyle, GemAssetText, GemAssetTitleStyle, GemAssetTrailingStyle, GemFeeAmount, GemHeaderActions,
    GemHeaderButton, GemHeaderButtonAction, GemNetworkAssetIds, GemNetworkAssetSections, GemPriceRow, GemRowText, GemSearchListRow, GemSelectAssetFlow, GemSelectAssetScope, GemSelectAssetSection, GemSelectAssetState, GemSelectAssetTitle,
    GemSelectAssetType, GemSelectRowAction, GemWalletSearchInput, GemWalletSearchLimits, GemWalletSearchResultsInput, GemWalletSearchResultsView, GemWalletSearchState, GemWalletSearchView, WalletSearchCounts,
};
use crate::config::search_config::{ASSETS_INITIAL_LIMIT, ASSETS_SEARCH_LIMIT, NFTS_PREVIEW_LIMIT, PERPETUALS_PREVIEW_LIMIT};
use crate::config::stake::EARN_OFFERED;
use crate::constants::ASSET_RESULTS_LIMIT;

pub const ASSET_UPDATE_INTERVAL_SECONDS: u32 = 3_600;

use crate::formatted_number::{GemFormattedNumber, GemValueTone};
use crate::models::custom_types::GemBigUint;
use crate::models::list::{GemInfoTopic, GemListRow, GemListRowIcon, GemListRowTitle, GemListSectionTitle, GemRowAction};
use crate::models::state::GemListPhase;
use crate::percentage::GemPercentageStyle;
use crate::perpetual::GemPerpetual;
use crate::precision::GemCurrencyStyle;
use crate::services::balance::rules::{balance_amount, balance_resource_rows};
use crate::services::balance::{GemAssetBalance, GemAssetBalanceRow, GemBalanceRow, GemBalanceRowValue};
use crate::services::empty_state::{GemEmptyState, GemEmptyStateAction, GemEmptyStateKind, screen_empty_state};
use crate::services::localization::GemLocalizedText;
use crate::services::nft::rules::{self as nft_rules, nft_chains};
use crate::services::perpetual::model::{perpetual_market_items, perpetual_market_sections};
use crate::services::price::rules::has_price;
use crate::services::price_alert::rules::{displayed_price_alert_ids, price_alert_toggle};
use crate::services::swap::GemSwapPairSuggestion;
use number_formatter::{CryptoFiatConverter, ValueStyle};

use crate::models::asset::{wallet_asset_is_enabled, wallet_default_assets};
use crate::services::collections::{missing_by, unique, unique_by};
use primitives::AssetType;

pub fn menu_rows(input: &GemAssetMenuInput) -> Vec<GemAssetMenuRow> {
    [
        Some(GemAssetMenuAction::Pin { is_pinned: input.is_pinned }),
        input.offers_hide.then_some(GemAssetMenuAction::Hide),
        (input.offers_add_to_wallet && !input.is_balance_enabled).then_some(GemAssetMenuAction::AddToWallet),
        (!input.address.is_empty()).then(|| GemAssetMenuAction::CopyAddress { address: input.address.clone() }),
    ]
    .into_iter()
    .flatten()
    .map(|action| GemAssetMenuRow { icon: menu_icon(&action), action })
    .collect()
}

fn menu_icon(action: &GemAssetMenuAction) -> GemAssetMenuIcon {
    match action {
        GemAssetMenuAction::Pin { is_pinned: true } => GemAssetMenuIcon::Unpin,
        GemAssetMenuAction::Pin { is_pinned: false } => GemAssetMenuIcon::Pin,
        GemAssetMenuAction::Hide => GemAssetMenuIcon::Hide,
        GemAssetMenuAction::AddToWallet => GemAssetMenuIcon::AddToWallet,
        GemAssetMenuAction::CopyAddress { .. } => GemAssetMenuIcon::Copy,
    }
}

pub fn asset_list_versions(versions: &ConfigVersions) -> [(AssetList, i32); 3] {
    [(AssetList::Buy, versions.fiat_on_ramp_assets), (AssetList::Sell, versions.fiat_off_ramp_assets), (AssetList::Swap, versions.swap_assets)]
}

pub fn is_asset_list_outdated(stored_version: Option<&str>, remote_version: i32) -> bool {
    stored_version != Some(remote_version.to_string().as_str())
}

pub fn asset_ids(ids: &[String]) -> Vec<AssetId> {
    ids.iter().filter_map(|id| AssetId::new(id)).collect()
}

pub fn asset_prices(assets: &[AssetBasic]) -> Vec<AssetPrice> {
    assets
        .iter()
        .filter_map(|asset| asset.price.as_ref().map(|price| AssetPrice::new(asset.asset.id.clone(), price.price, price.price_change_percentage_24h, price.updated_at)))
        .collect()
}

pub fn default_asset(chain: Chain, asset_type: AssetType) -> Option<Asset> {
    wallet_default_assets(chain).into_iter().find(|asset| asset.asset_type == asset_type)
}

pub fn fee_asset_id(asset_id: &AssetId) -> AssetId {
    let chain = asset_id.chain;
    match chain {
        Chain::Tempo => asset_id.clone(),
        Chain::HyperCore => default_asset(chain, AssetType::TOKEN).map(|asset| asset.id).unwrap_or_else(|| asset_id.clone()),
        _ => AssetId::from_chain(chain),
    }
}

pub fn fee_asset(asset: Asset) -> Asset {
    let fee_asset_id = fee_asset_id(&asset.id);
    if fee_asset_id == asset.id {
        return asset;
    }
    if fee_asset_id.is_native() {
        return Asset::from_chain(fee_asset_id.chain);
    }
    wallet_default_assets(fee_asset_id.chain).into_iter().find(|known| known.id == fee_asset_id).unwrap_or(asset)
}

pub fn default_asset_basic(asset: Asset) -> AssetBasic {
    let asset_id = asset.id.clone();
    AssetBasic::new(asset, AssetProperties::default(asset_id.clone()), AssetScore::new(asset_id.default_rank()))
}

pub fn merge_assets(assets: Vec<AssetBasic>, tokens: Vec<AssetBasic>) -> Vec<AssetBasic> {
    unique_by(assets.into_iter().chain(tokens), |asset| asset.asset.id.clone())
}

pub fn default_assets() -> Vec<AssetBasic> {
    Chain::all()
        .into_iter()
        .flat_map(|chain| std::iter::once(Asset::from_chain(chain)).chain(wallet_default_assets(chain)))
        .map(default_asset_basic)
        .collect()
}

pub fn changed_assets(assets: Vec<AssetBasic>, stored: &[AssetBasic]) -> Vec<AssetBasic> {
    let stored: HashMap<&AssetId, &AssetBasic> = stored.iter().map(|basic| (&basic.asset.id, basic)).collect();
    assets
        .into_iter()
        .filter(|basic| match stored.get(&basic.asset.id) {
            Some(current) => !is_persisted_same(basic, current),
            None => true,
        })
        .collect()
}

fn is_persisted_same(left: &AssetBasic, right: &AssetBasic) -> bool {
    as_persisted(left) == as_persisted(right)
}

fn as_persisted(basic: &AssetBasic) -> AssetBasic {
    AssetBasic {
        asset: basic.asset.clone(),
        properties: AssetProperties {
            has_price: false,
            ..basic.properties.clone()
        },
        score: AssetScore {
            rank_type: AssetRank::Unknown,
            ..basic.score.clone()
        },
        price: None,
    }
}

pub fn missing_assets(assets: Vec<AssetBasic>, existing: Vec<AssetId>) -> Vec<AssetBasic> {
    missing_by(assets, existing, |asset| asset.asset.id.clone())
}

pub fn with_chain_flags(assets: &[AssetBasic]) -> Vec<AssetBasic> {
    assets
        .iter()
        .map(|basic| {
            let chain_properties = AssetProperties::default(basic.asset.id.clone());
            AssetBasic {
                properties: AssetProperties {
                    is_stakeable: chain_properties.is_stakeable,
                    is_swapable: chain_properties.is_swapable,
                    ..basic.properties.clone()
                },
                ..basic.clone()
            }
        })
        .collect()
}

pub fn default_token_chain(chains: &[Chain]) -> Option<Chain> {
    chains.iter().find(|chain| **chain == Chain::Ethereum).or_else(|| chains.first()).copied()
}

pub fn token_chains(wallet: &Wallet) -> Vec<Chain> {
    let mut chains = unique(wallet.accounts.iter().map(|account| account.chain).filter(|chain| chain.default_asset_type().is_some()));
    chains.sort_by_key(|chain| std::cmp::Reverse(AssetId::from_chain(*chain).default_rank()));
    chains
}

pub fn popular_asset_ids() -> Vec<AssetId> {
    [Chain::Bitcoin, Chain::Ethereum, Chain::Solana].into_iter().map(AssetId::from_chain).collect()
}

pub fn can_open(wallet: &Wallet, asset_id: &AssetId) -> bool {
    (asset_id.is_token() || asset_id.chain.has_native_asset()) && wallet.account(asset_id.chain).is_some()
}

pub fn default_balances(wallet: &Wallet) -> (Vec<AssetId>, Vec<AssetId>) {
    unique(wallet.accounts.iter().flat_map(|account| {
        let chain = account.chain;
        let native = (chain.rank() >= 0).then(|| AssetId::from_chain(chain));
        native.into_iter().chain(wallet_default_assets(chain).into_iter().map(|asset| asset.id))
    }))
    .into_iter()
    .partition(|asset_id| wallet_asset_is_enabled(asset_id.clone(), wallet.wallet_type))
}

pub fn network_destination(asset_id: &AssetId) -> Option<GemAssetNetworkDestination> {
    let chain = asset_id.chain;
    if asset_id.is_token() && chain.has_native_asset() {
        return Some(GemAssetNetworkDestination::Asset { asset: Asset::from_chain(chain) });
    }
    chain.default_asset_type().is_some().then_some(GemAssetNetworkDestination::Assets { chain })
}

pub fn verification_status(asset: &Asset, rank: i32) -> Option<VerificationStatus> {
    if asset.id.is_native() {
        return None;
    }
    match VerificationStatus::from_rank(rank) {
        VerificationStatus::Verified => None,
        status @ (VerificationStatus::Unverified | VerificationStatus::Suspicious) => Some(status),
    }
}

fn verification_row(asset: &Asset, rank: i32) -> Option<GemListRow> {
    verification_status(asset, rank)
        .filter(|status| *status == VerificationStatus::Unverified)
        .map(|status| GemListRow::Verification {
            title: GemListRowTitle::Status,
            status,
            info: Some(GemInfoTopic::AssetStatus { status }),
        })
}

fn with_filter(mut flow: GemSelectAssetFlow, filter: Option<GemAssetFilter>) -> GemSelectAssetFlow {
    flow.filters.extend(filter);
    flow
}

pub fn asset_text(asset: &Asset) -> GemAssetText {
    let network_name = ChainAsset::from_chain(asset.chain()).network_name;
    GemAssetText {
        asset: asset.clone(),
        icon: super::icon::asset_icon(&asset.id),
        title: match asset.name == asset.symbol {
            true => asset.name.clone(),
            false => format!("{} ({})", asset.name, asset.symbol),
        },
        subtitle_symbol: (asset.name != asset.symbol).then(|| asset.symbol.clone()),
        network_full_name: match asset.id.token_subtype() {
            AssetSubtype::NATIVE => network_name.clone(),
            AssetSubtype::TOKEN => format!("{} ({})", network_name, asset.asset_type.as_ref()),
        },
        network_name,
    }
}

pub fn asset_row_text(asset: &Asset, style: GemAssetRowStyle) -> GemAssetRowText {
    let chain_asset = ChainAsset::from_chain(asset.chain());
    let title = match style.title {
        GemAssetTitleStyle::Asset => asset.name.clone(),
        GemAssetTitleStyle::CanonicalAsset => match asset.id.token_subtype() {
            AssetSubtype::NATIVE => chain_asset.asset.name.clone(),
            AssetSubtype::TOKEN => asset.name.clone(),
        },
        GemAssetTitleStyle::Network => chain_asset.network_name.clone(),
    };
    GemAssetRowText {
        symbol: (style.shows_symbol && title != asset.symbol).then(|| asset.symbol.clone()),
        network: (style.subtitle == GemAssetSubtitleStyle::Network && !asset.id.is_native()).then(|| chain_asset.network_name.clone()),
        title,
    }
}

pub fn asset_row(asset: &Asset, style: GemAssetRowStyle) -> GemAssetItemRow {
    let text = asset_row_text(asset, style);
    GemAssetItemRow {
        icon: match style.title {
            GemAssetTitleStyle::Network => super::icon::chain_icon(asset.chain()),
            GemAssetTitleStyle::Asset | GemAssetTitleStyle::CanonicalAsset => super::icon::asset_icon(&asset.id),
        },
        title: text.title,
        title_extra: text.symbol,
        subtitle: text.network.map(|network| GemRowText::neutral(GemLocalizedText::Text { text: network })),
        subtitle_extra: None,
        trailing: GemAssetItemTrailing::None,
        masks_balance: false,
    }
}

pub fn asset_list_row(data: &AssetData, currency: &Currency, scope: GemAssetBalanceScope, style: GemAssetRowStyle) -> GemAssetItemRow {
    let asset = &data.asset;
    let balance = GemAssetBalance::from(data);
    let value = match scope {
        GemAssetBalanceScope::Total => balance.total(),
        GemAssetBalanceScope::Available => balance.available,
    };
    let price = data.price.as_ref().map(|price| price.price).filter(|price| price.is_finite());
    let change = data.price.as_ref().map(|price| price.price_change_percentage_24h).filter(|change| change.is_finite());
    let row = asset_row(asset, style);
    let prices = price_row(price, change, currency.clone(), GemCurrencyStyle::Short);
    let (subtitle, subtitle_extra) = match style.subtitle {
        GemAssetSubtitleStyle::Price => (prices.price.map(GemRowText::neutral_number), prices.change.map(GemRowText::number)),
        GemAssetSubtitleStyle::Network => (row.subtitle, None),
    };
    GemAssetItemRow {
        subtitle,
        subtitle_extra,
        trailing: match style.trailing {
            GemAssetTrailingStyle::Balance => GemAssetItemTrailing::Value {
                value: balance_text(&value, asset),
                extra: fiat_amount_of(asset, &value, price, currency.clone(), GemCurrencyStyle::Short).map(GemRowText::neutral_number),
            },
            GemAssetTrailingStyle::Toggle => GemAssetItemTrailing::Toggle { is_on: data.metadata.is_balance_enabled },
            GemAssetTrailingStyle::Copy => GemAssetItemTrailing::Copy,
            GemAssetTrailingStyle::None => GemAssetItemTrailing::None,
        },
        masks_balance: style.trailing == GemAssetTrailingStyle::Balance,
        ..row
    }
}

pub fn balance_text(value: &GemBigUint, asset: &Asset) -> GemRowText {
    GemRowText::number(GemFormattedNumber {
        tone: if *value > GemBigUint::ZERO { GemValueTone::Plain } else { GemValueTone::Neutral },
        ..crate::services::balance::rules::balance_amount_styled(value, asset, ValueStyle::Short)
    })
}

pub fn wallet_asset_row_style() -> GemAssetRowStyle {
    GemAssetRowStyle {
        title: GemAssetTitleStyle::CanonicalAsset,
        shows_symbol: false,
        subtitle: GemAssetSubtitleStyle::Price,
        trailing: GemAssetTrailingStyle::Balance,
    }
}

fn select_asset_title(select_type: &GemSelectAssetType) -> GemSelectAssetTitle {
    match select_type {
        GemSelectAssetType::Send => GemSelectAssetTitle::Send,
        GemSelectAssetType::Receive => GemSelectAssetTitle::Receive,
        GemSelectAssetType::ReceiveCollection => GemSelectAssetTitle::ReceiveCollection,
        GemSelectAssetType::Buy => GemSelectAssetTitle::Buy,
        GemSelectAssetType::SwapPay => GemSelectAssetTitle::SwapPay,
        GemSelectAssetType::SwapReceive { .. } => GemSelectAssetTitle::SwapReceive,
        GemSelectAssetType::Payment { .. } => GemSelectAssetTitle::PayWith,
        GemSelectAssetType::Manage => GemSelectAssetTitle::ManageTokenList,
        GemSelectAssetType::PriceAlert => GemSelectAssetTitle::SelectAsset,
        GemSelectAssetType::Deposit => GemSelectAssetTitle::Deposit,
        GemSelectAssetType::Withdraw => GemSelectAssetTitle::Withdraw,
        GemSelectAssetType::WalletSearch | GemSelectAssetType::WalletSearchResults => GemSelectAssetTitle::Search,
    }
}

fn select_asset_section(select_type: &GemSelectAssetType) -> GemSelectAssetSection {
    match select_type {
        GemSelectAssetType::ReceiveCollection => GemSelectAssetSection::Networks,
        GemSelectAssetType::Send
        | GemSelectAssetType::Receive
        | GemSelectAssetType::Buy
        | GemSelectAssetType::SwapPay
        | GemSelectAssetType::SwapReceive { .. }
        | GemSelectAssetType::Payment { .. }
        | GemSelectAssetType::Manage
        | GemSelectAssetType::PriceAlert
        | GemSelectAssetType::Deposit
        | GemSelectAssetType::Withdraw
        | GemSelectAssetType::WalletSearch
        | GemSelectAssetType::WalletSearchResults => GemSelectAssetSection::Assets,
    }
}

pub fn select_asset_flow(select_type: GemSelectAssetType, assets: Option<GemAssetFilter>) -> GemSelectAssetFlow {
    let style = |shows_symbol: bool, subtitle: GemAssetSubtitleStyle, trailing: GemAssetTrailingStyle| GemAssetRowStyle {
        title: GemAssetTitleStyle::CanonicalAsset,
        shows_symbol,
        subtitle,
        trailing,
    };
    let title = select_asset_title(&select_type);
    let assets_section = select_asset_section(&select_type);
    let flow = |row_action: GemSelectRowAction, action: Option<GemAssetAction>| GemSelectAssetFlow {
        title,
        assets_section,
        row_style: style(false, GemAssetSubtitleStyle::Network, GemAssetTrailingStyle::Balance),
        row_action,
        action,
        scope: GemSelectAssetScope::Wallet,
        filters: action.map(|action| action.filters()).unwrap_or_default(),
        network_search: false,
        chain_filter: false,
        recents: false,
        popular_section: false,
        balance_filter: false,
        add_custom_token: false,
        display_asset: None,
    };
    match select_type {
        GemSelectAssetType::Send => GemSelectAssetFlow {
            chain_filter: true,
            recents: true,
            ..flow(GemSelectRowAction::Navigate, Some(GemAssetAction::Send))
        },
        GemSelectAssetType::Receive => GemSelectAssetFlow {
            row_style: style(true, GemAssetSubtitleStyle::Network, GemAssetTrailingStyle::Copy),
            network_search: true,
            chain_filter: true,
            recents: true,
            ..flow(GemSelectRowAction::Navigate, Some(GemAssetAction::Receive))
        },
        GemSelectAssetType::ReceiveCollection => with_filter(
            GemSelectAssetFlow {
                row_style: GemAssetRowStyle {
                    title: GemAssetTitleStyle::Network,
                    ..style(false, GemAssetSubtitleStyle::Network, GemAssetTrailingStyle::Copy)
                },
                network_search: true,
                recents: true,
                ..flow(GemSelectRowAction::Navigate, Some(GemAssetAction::Receive))
            },
            Some(GemAssetFilter::asset_ids(nft_chains().into_iter().map(AssetId::from_chain).collect())),
        ),
        GemSelectAssetType::Buy => GemSelectAssetFlow {
            network_search: true,
            chain_filter: true,
            recents: true,
            popular_section: true,
            ..flow(GemSelectRowAction::Navigate, Some(GemAssetAction::Buy))
        },
        GemSelectAssetType::SwapPay => GemSelectAssetFlow {
            chain_filter: true,
            recents: true,
            ..flow(GemSelectRowAction::Select, Some(GemAssetAction::SwapPay))
        },
        GemSelectAssetType::SwapReceive { .. } => with_filter(
            GemSelectAssetFlow {
                network_search: true,
                chain_filter: true,
                recents: true,
                ..flow(GemSelectRowAction::Select, Some(GemAssetAction::SwapReceive))
            },
            assets,
        ),
        GemSelectAssetType::Payment { asset_ids } => with_filter(flow(GemSelectRowAction::Select, None), Some(GemAssetFilter::asset_ids(asset_ids))),
        GemSelectAssetType::Manage => with_filter(
            GemSelectAssetFlow {
                row_style: style(true, GemAssetSubtitleStyle::Network, GemAssetTrailingStyle::Toggle),
                network_search: true,
                chain_filter: true,
                balance_filter: true,
                add_custom_token: true,
                ..flow(GemSelectRowAction::Toggle, None)
            },
            Some(GemAssetFilter::Enabled),
        ),
        GemSelectAssetType::PriceAlert => with_filter(
            GemSelectAssetFlow {
                row_style: style(true, GemAssetSubtitleStyle::Price, GemAssetTrailingStyle::None),
                network_search: true,
                chain_filter: true,
                popular_section: true,
                scope: GemSelectAssetScope::AllAssets,
                ..flow(GemSelectRowAction::Select, None)
            },
            Some(GemAssetFilter::Enabled),
        ),
        GemSelectAssetType::Deposit => with_filter(
            GemSelectAssetFlow {
                filters: vec![GemAssetFilter::HasAvailableBalance],
                ..flow(GemSelectRowAction::Navigate, None)
            },
            Some(assets.unwrap_or_else(|| GemAssetFilter::asset_ids(GemPerpetual::new(PerpetualProvider::Hypercore).deposit_assets(PerpetualAccountMode::Unified).into_iter().map(|asset| asset.id).collect()))),
        ),
        GemSelectAssetType::Withdraw => with_filter(
            GemSelectAssetFlow {
                display_asset: Some(GemPerpetual::new(PerpetualProvider::Hypercore).deposit_asset()),
                ..flow(GemSelectRowAction::Navigate, None)
            },
            Some(GemAssetFilter::asset_ids(vec![HYPERCORE_PERPETUAL_USDC.id.clone()])),
        ),
        GemSelectAssetType::WalletSearch => GemSelectAssetFlow {
            row_style: GemAssetRowStyle {
                title: GemAssetTitleStyle::Asset,
                ..style(false, GemAssetSubtitleStyle::Price, GemAssetTrailingStyle::Balance)
            },
            network_search: true,
            recents: true,
            add_custom_token: true,
            ..flow(GemSelectRowAction::Navigate, Some(GemAssetAction::Open))
        },
        GemSelectAssetType::WalletSearchResults => GemSelectAssetFlow {
            row_style: GemAssetRowStyle {
                title: GemAssetTitleStyle::Asset,
                ..style(false, GemAssetSubtitleStyle::Price, GemAssetTrailingStyle::Balance)
            },
            ..flow(GemSelectRowAction::Navigate, Some(GemAssetAction::Open))
        },
    }
}

pub fn network_asset_sections(active: Vec<AssetId>, pinned: &[AssetId], hidden: Vec<AssetId>) -> GemNetworkAssetIds {
    let (pinned, unpinned): (Vec<AssetId>, Vec<AssetId>) = active.into_iter().filter(AssetId::is_token).partition(|id| pinned.contains(id));
    let hidden: Vec<AssetId> = hidden.into_iter().filter(AssetId::is_token).collect();
    let sections = GemNetworkAssetSections {
        shows_pinned: !pinned.is_empty(),
        shows_unpinned: !unpinned.is_empty(),
        shows_hidden: !hidden.is_empty(),
        phase: GemListPhase::local(
            !pinned.is_empty() || !unpinned.is_empty() || !hidden.is_empty(),
            screen_empty_state(GemEmptyStateKind::NetworkAssets, false, &[GemEmptyStateAction::ManageTokenList]),
        ),
    };
    GemNetworkAssetIds { pinned, unpinned, hidden, sections }
}

pub fn asset_sections(ids: Vec<AssetId>, pinned_ids: Vec<AssetId>, shows_popular: bool, popular_ids: Vec<AssetId>) -> GemAssetSectionIds {
    let pinned_ids: HashSet<AssetId> = pinned_ids.into_iter().collect();
    let popular_ids: HashSet<AssetId> = match shows_popular {
        true => popular_ids.into_iter().collect(),
        false => HashSet::new(),
    };
    ids.into_iter().fold(GemAssetSectionIds::default(), |mut sections, id| {
        match (pinned_ids.contains(&id), popular_ids.contains(&id)) {
            (true, _) => sections.pinned.push(id),
            (false, true) => sections.popular.push(id),
            (false, false) => sections.assets.push(id),
        }
        sections
    })
}

fn wallet_search_state(counts: &WalletSearchCounts, is_loading: bool) -> GemWalletSearchState {
    let shown = counts.recents + counts.pinned_assets + counts.assets + counts.pinned_perpetuals + counts.perpetuals + counts.lists + counts.nfts;
    GemWalletSearchState {
        phase: match (shown > 0, is_loading) {
            (true, _) => GemSelectAssetState::Idle,
            (false, true) => GemSelectAssetState::Loading,
            (false, false) => GemSelectAssetState::Empty,
        },
        shows_recents: counts.recents > 0,
        shows_pinned: counts.pinned_assets > 0 || counts.pinned_perpetuals > 0,
        shows_assets: counts.assets > 0,
        shows_pinned_perpetuals: counts.pinned_perpetuals > 0,
        shows_perpetuals: counts.perpetuals > 0,
        shows_lists: counts.lists > 0,
        shows_nfts: counts.nfts > 0,
    }
}

pub fn wallet_search_view(input: GemWalletSearchInput, shows_recents: bool, shows_perpetuals: bool, shows_add_token: bool) -> GemWalletSearchView {
    let assets = asset_sections(input.asset_ids, input.pinned_asset_ids, false, Vec::new());
    let perpetuals = perpetual_market_sections(if shows_perpetuals { input.perpetuals } else { Vec::new() });
    let lists: Vec<GemSearchListRow> = input.lists.into_iter().map(GemSearchListRow::new).collect();
    let nfts = nft_rules::entries(nft_rules::search_collections(input.collections, &input.query));
    let counts = WalletSearchCounts {
        recents: if shows_recents { input.recents } else { 0 },
        pinned_assets: assets.pinned.len(),
        assets: assets.assets.len(),
        pinned_perpetuals: perpetuals.pinned.len(),
        perpetuals: perpetuals.markets.len(),
        lists: lists.len(),
        nfts: nfts.len(),
    };
    let assets_limit = assets_preview_limit(&input.query);
    GemWalletSearchView {
        state: wallet_search_state(&counts, input.is_loading),
        pinned_asset_ids: assets.pinned,
        asset_ids: preview(assets.assets, assets_limit),
        has_more_assets: counts.pinned_assets + counts.assets > assets_limit,
        pinned_perpetuals: perpetuals.pinned,
        perpetuals: preview(perpetuals.markets, PERPETUALS_PREVIEW_LIMIT),
        has_more_perpetuals: counts.perpetuals > PERPETUALS_PREVIEW_LIMIT,
        lists,
        nfts: preview(nfts, NFTS_PREVIEW_LIMIT),
        has_more_nfts: counts.nfts > NFTS_PREVIEW_LIMIT,
        empty_state: search_assets_empty_state(shows_add_token),
    }
}

pub fn wallet_search_results_view(input: GemWalletSearchResultsInput, shows_perpetuals: bool) -> GemWalletSearchResultsView {
    let assets = asset_sections(input.asset_ids, input.pinned_asset_ids, false, Vec::new());
    let perpetuals = match shows_perpetuals && input.scope.includes_perpetuals() {
        true => preview(perpetual_market_items(input.perpetuals), ASSET_RESULTS_LIMIT),
        false => Vec::new(),
    };
    let counts = WalletSearchCounts {
        pinned_assets: assets.pinned.len(),
        assets: assets.assets.len(),
        perpetuals: perpetuals.len(),
        ..Default::default()
    };
    GemWalletSearchResultsView {
        state: wallet_search_state(&counts, input.is_loading),
        pinned_asset_ids: assets.pinned,
        asset_ids: assets.assets,
        perpetuals,
    }
}

fn preview<T>(items: Vec<T>, limit: usize) -> Vec<T> {
    items.into_iter().take(limit).collect()
}

pub fn search_assets_empty_state(shows_add_token: bool) -> GemEmptyState {
    screen_empty_state(GemEmptyStateKind::SearchAssets, false, if shows_add_token { &[GemEmptyStateAction::AddCustomToken] } else { &[] })
}

pub fn wallet_search_limits(query: &str) -> GemWalletSearchLimits {
    GemWalletSearchLimits {
        window: assets_preview_limit(query) + 1,
        results: ASSET_RESULTS_LIMIT,
    }
}

fn assets_preview_limit(query: &str) -> usize {
    match query.trim().is_empty() {
        true => ASSETS_INITIAL_LIMIT,
        false => ASSETS_SEARCH_LIMIT,
    }
}

pub fn asset_title(asset: &Asset) -> String {
    match asset.id.token_subtype() {
        AssetSubtype::NATIVE => Asset::from_chain(asset.chain()).name,
        AssetSubtype::TOKEN => asset.name.clone(),
    }
}

pub fn fiat_value(asset: &Asset, balance: &GemAssetBalance, price: Option<f64>, currency: Currency) -> Option<GemFormattedNumber> {
    fiat_amount_of(asset, &balance.total(), price, currency, GemCurrencyStyle::Currency)
}

pub fn fee_amount(asset: &Asset, value: &num_bigint::BigInt, price: Option<f64>, currency: Currency) -> GemFeeAmount {
    let amount = GemFormattedNumber::asset_amount(value, asset, ValueStyle::Auto);
    GemFeeAmount {
        fiat: price.map(|price| GemFormattedNumber::currency(amount.value * price, currency, GemCurrencyStyle::Currency)),
        amount,
    }
}

pub fn fiat_amount_of(asset: &Asset, value: &num_bigint::BigUint, price: Option<f64>, currency: Currency, style: GemCurrencyStyle) -> Option<GemFormattedNumber> {
    let value = CryptoFiatConverter::to_fiat_as_f64(value, asset.decimals, price?).ok()?;
    (value > 0.0).then(|| GemFormattedNumber::currency(value, currency, style))
}

pub fn price_row(price: Option<f64>, change: Option<f64>, currency: Currency, style: GemCurrencyStyle) -> GemPriceRow {
    GemPriceRow {
        price: price.filter(|price| *price > 0.0).map(|price| GemFormattedNumber::currency(price, currency, style)),
        change: change.map(|change| GemFormattedNumber::percentage(change, GemPercentageStyle::Signed).toned()),
    }
}

fn apr(apr: Option<f64>) -> Option<GemFormattedNumber> {
    apr.filter(|apr| *apr > 0.0).map(|apr| GemFormattedNumber::percentage(apr, GemPercentageStyle::Unsigned))
}

pub fn balance_rows(asset: &Asset, metadata: &AssetMetaData, balance: &GemAssetBalance) -> Vec<GemAssetBalanceRow> {
    balance
        .detail_rows(asset.chain(), metadata.is_stake_enabled)
        .into_iter()
        .map(|row| {
            let value = match &row {
                GemBalanceRow::Staked { value } if *value == GemBigUint::ZERO => GemBalanceRowValue::Apr { apr: apr(metadata.staking_apr) },
                GemBalanceRow::Earn { value } if *value == GemBigUint::ZERO => GemBalanceRowValue::Apr { apr: apr(metadata.earn_apr) },
                GemBalanceRow::Available { .. } | GemBalanceRow::Staked { .. } | GemBalanceRow::Earn { .. } | GemBalanceRow::PendingUnconfirmed { .. } | GemBalanceRow::Reserved { .. } => {
                    GemBalanceRowValue::Amount { amount: balance_amount(&row.value(), asset) }
                }
            };
            GemAssetBalanceRow { row, value }
        })
        .collect()
}

pub struct DetailsSectionsInput<'a> {
    pub wallet_type: WalletType,
    pub asset: &'a Asset,
    pub metadata: &'a AssetMetaData,
    pub balance: &'a GemAssetBalance,
    pub price: Option<f64>,
    pub price_change_percentage_24h: Option<f64>,
    pub currency: Currency,
    pub price_alerts: Option<&'a [PriceAlert]>,
    pub fee_balance_metadata: Option<BalanceMetadata>,
    pub banner_events: &'a [BannerEvent],
    pub related_asset: Option<Asset>,
}

pub fn related_asset(asset_id: &AssetId, wallet: &Wallet) -> Option<Asset> {
    (*asset_id == AssetId::from_chain(Chain::Bitcoin) && wallet.account(Chain::Lightning).is_some()).then(|| Asset::from_chain(Chain::Lightning))
}

pub fn details_sections(input: DetailsSectionsInput) -> Vec<GemAssetDetailSection> {
    let DetailsSectionsInput {
        wallet_type,
        asset,
        metadata,
        balance,
        price,
        price_change_percentage_24h,
        currency,
        price_alerts,
        fee_balance_metadata,
        banner_events,
        related_asset,
    } = input;
    let chain = asset.chain();
    let allows_actions = allows_actions(banner_events);
    let displayed_alerts = price_alerts.map(|alerts| displayed_price_alert_ids(alerts.to_vec()).len()).unwrap_or_default();
    let quoted = price_row(price, price_change_percentage_24h, currency, GemCurrencyStyle::Currency);
    let row = |row: GemListRow, action: Option<GemRowAction>| GemAssetDetailRow::Row { row, action };
    let network = |asset: &Asset, action: GemRowAction| {
        row(
            GemListRow::Network {
                title: GemListRowTitle::Network,
                chain: asset.chain(),
                name: asset_text(asset).network_full_name,
            },
            Some(action),
        )
    };
    let link = |title: GemListRowTitle, value: Option<String>, icon: GemListRowIcon, action: GemRowAction| GemAssetDetailRow::Row {
        row: GemListRow::Link { title, value, icon, action: action.clone() },
        action: Some(action),
    };
    let section = |title: GemListSectionTitle, rows: Vec<GemAssetDetailRow>| (!rows.is_empty()).then_some(GemAssetDetailSection { title, rows });
    let pin = match metadata.is_pinned {
        true => link(GemListRowTitle::Unpin, None, GemListRowIcon::Unpin, GemRowAction::Pin),
        false => link(GemListRowTitle::Pin, None, GemListRowIcon::Pin, GemRowAction::Pin),
    };
    let shows_earn = EARN_OFFERED && metadata.is_earn_enabled && wallet_type != WalletType::View && allows_actions && balance.earn == GemBigUint::ZERO;
    let shows_resources = crate::services::stake::rules::uses_freeze(chain);
    [
        section(GemListSectionTitle::None, verification_row(asset, metadata.rank_score).map(|status| row(status, None)).into_iter().collect()),
        section(
            GemListSectionTitle::Manage,
            match metadata.is_balance_enabled {
                true => vec![],
                false => vec![pin, link(GemListRowTitle::AddToWallet, None, GemListRowIcon::AddToWallet, GemRowAction::AddToWallet)],
            },
        ),
        section(
            GemListSectionTitle::None,
            [
                Some(row(
                    GemListRow::Quote {
                        title: GemListRowTitle::Price,
                        value: quoted.price,
                        change: quoted.change,
                    },
                    Some(GemRowAction::Price),
                )),
                (has_price(price) && displayed_alerts > 0).then(|| link(GemListRowTitle::PriceAlerts, Some(displayed_alerts.to_string()), GemListRowIcon::None, GemRowAction::PriceAlerts)),
                Some(network(asset, GemRowAction::Network)),
                related_asset.map(|related| network(&related, GemRowAction::Asset { asset: related.clone() })),
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
        section(
            GemListSectionTitle::Balances,
            balance_rows(asset, metadata, balance)
                .into_iter()
                .map(|row| GemAssetDetailRow::Balance {
                    action: balance_action(&row.row, allows_actions),
                    row,
                })
                .collect(),
        ),
        section(
            GemListSectionTitle::None,
            match shows_earn {
                true => vec![row(crate::services::stake::rules::earn_apr_row(&[], metadata.earn_apr), Some(GemRowAction::Earn))],
                false => vec![],
            },
        ),
        section(
            GemListSectionTitle::Resources,
            match shows_resources {
                true => balance_resource_rows(fee_balance_metadata).into_iter().map(|resource| row(resource, None)).collect(),
                false => vec![],
            },
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn asset_options(address_link: Option<BlockExplorerLink>, token_link: Option<BlockExplorerLink>) -> Vec<GemAssetOption> {
    [
        address_link.map(|link| GemAssetOption::ViewAddress { link }),
        token_link.map(|link| GemAssetOption::ViewToken { link }),
        Some(GemAssetOption::Share),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn balance_action(row: &GemBalanceRow, allows_actions: bool) -> Option<GemRowAction> {
    match row {
        GemBalanceRow::Staked { .. } => allows_actions.then_some(GemRowAction::Stake),
        GemBalanceRow::Earn { .. } => allows_actions.then_some(GemRowAction::Earn),
        GemBalanceRow::Reserved { url: Some(url), .. } => Some(GemRowAction::Explorer { url: url.clone() }),
        GemBalanceRow::Available { .. } | GemBalanceRow::PendingUnconfirmed { .. } | GemBalanceRow::Reserved { url: None, .. } => None,
    }
}

pub fn header_actions(wallet_type: WalletType, asset_id: &AssetId, metadata: &AssetMetaData, banner_events: &[BannerEvent], swap_pair: &GemSwapPairSuggestion) -> GemHeaderActions {
    if wallet_type == WalletType::View {
        return GemHeaderActions::WatchOnly;
    }
    let buttons_enabled = allows_actions(banner_events);
    let asset_id = Some(asset_id.clone());
    GemHeaderActions::Buttons {
        buttons: [
            Some(GemHeaderButtonAction::Send { asset_id: asset_id.clone() }),
            Some(GemHeaderButtonAction::Receive { asset_id: asset_id.clone() }),
            metadata.is_buy_enabled.then_some(GemHeaderButtonAction::Buy { asset_id }),
            metadata.is_swap_enabled.then(|| GemHeaderButtonAction::Swap {
                pay_asset_id: Some(swap_pair.pay_asset_id.clone()),
                receive_asset_id: swap_pair.receive_asset_id.clone(),
            }),
        ]
        .into_iter()
        .flatten()
        .map(|action| GemHeaderButton::new(action, buttons_enabled))
        .collect(),
    }
}

pub fn details_state(wallet_type: WalletType, metadata: &AssetMetaData, banner_events: &[BannerEvent], price_alerts: Option<&[PriceAlert]>) -> GemAssetDetailsState {
    let is_view_only = wallet_type == WalletType::View;
    GemAssetDetailsState {
        is_view_only,
        shows_banners: !banner_events.is_empty(),
        price_alert: price_alerts.map(price_alert_toggle),
        empty_state: screen_empty_state(
            GemEmptyStateKind::Asset,
            is_view_only,
            match (allows_actions(banner_events), metadata.is_buy_enabled, metadata.is_swap_enabled) {
                (true, true, _) => &[GemEmptyStateAction::Buy],
                (true, false, true) => &[GemEmptyStateAction::Swap],
                (true, false, false) | (false, _, _) => &[],
            },
        ),
    }
}

fn allows_actions(banner_events: &[BannerEvent]) -> bool {
    !banner_events.iter().any(|event| matches!(event, BannerEvent::ActivateAsset | BannerEvent::AccountBlockedMultiSignature))
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_a_token_pays_fees_in_its_chain_coin_except_where_the_chain_charges_in_a_token() {
        let token = AssetId::from_token(Chain::Ethereum, "0xusdc");

        assert_eq!(fee_asset_id(&token), AssetId::from_chain(Chain::Ethereum));
        assert_eq!(fee_asset_id(&AssetId::from_chain(Chain::Bitcoin)), AssetId::from_chain(Chain::Bitcoin));
        let tempo = AssetId::from_token(Chain::Tempo, "0xusdc");
        assert_eq!(fee_asset_id(&tempo), tempo, "Tempo charges the fee in the token it moves");
        assert_eq!(
            Some(fee_asset_id(&AssetId::from_chain(Chain::HyperCore))),
            default_asset(Chain::HyperCore, AssetType::TOKEN).map(|asset| asset.id),
            "HyperCore charges its fees in its default token"
        );
    }

    #[test]
    fn test_changed_assets_drops_identical_rows_and_keeps_real_edits() {
        let ethereum = default_asset_basic(Asset::from_chain(Chain::Ethereum));
        let bitcoin = default_asset_basic(Asset::from_chain(Chain::Bitcoin));
        let stored = vec![ethereum.clone()];

        let mut renamed = ethereum.clone();
        renamed.asset.name = "Ethereum Mainnet".to_string();
        let mut reranked = ethereum.clone();
        reranked.score.rank += 5;
        let mut unstakeable = ethereum.clone();
        unstakeable.properties.is_stakeable = !ethereum.properties.is_stakeable;

        assert!(changed_assets(vec![ethereum.clone()], &stored).is_empty(), "an unchanged row is not written again");
        assert_eq!(changed_assets(vec![bitcoin.clone()], &stored), vec![bitcoin]);
        assert_eq!(changed_assets(vec![renamed.clone()], &stored), vec![renamed]);
        assert_eq!(changed_assets(vec![reranked.clone()], &stored), vec![reranked], "rank is persisted, so it counts as a change");
        assert_eq!(changed_assets(vec![unstakeable.clone()], &stored), vec![unstakeable], "properties are persisted too");
        let mut imaged = ethereum.clone();
        imaged.properties.has_image = !ethereum.properties.has_image;
        assert_eq!(changed_assets(vec![imaged.clone()], &stored), vec![imaged], "every property both stores keep counts as a change");
        assert!(changed_assets(vec![], &stored).is_empty());
    }

    #[test]
    fn test_asset_text_names_the_asset_and_its_network_once() {
        let ethereum = asset_text(&Asset::from_chain(Chain::Ethereum));
        assert_eq!(ethereum.title, "Ethereum (ETH)");
        assert_eq!(ethereum.subtitle_symbol.as_deref(), Some("ETH"));
        assert_eq!(ethereum.network_full_name, "Ethereum", "a coin's network needs no type");

        let token = Asset::new(AssetId::from_token(Chain::Ethereum, "0xusdc"), "USDC".into(), "USDC".into(), 6, primitives::AssetType::ERC20);
        let usdc = asset_text(&token);
        assert_eq!(usdc.title, "USDC", "a name that already is the symbol is not repeated");
        assert_eq!(usdc.subtitle_symbol, None);
        assert_eq!(usdc.network_full_name, "Ethereum (ERC20)");
    }

    #[test]
    fn test_a_list_row_carries_the_balance_its_fiat_and_whether_there_is_any() {
        let usdc = Asset::mock_ethereum_usdc();
        let row = |balance: Balance, scope, price: Option<f64>| {
            let data = AssetData {
                price: price.map(|price| Price::new(price, -2.5, DateTime::now(), PriceProvider::Coingecko)),
                ..AssetData::mock(usdc.clone(), balance)
            };
            asset_list_row(&data, &Currency::USD, scope, wallet_asset_row_style())
        };
        let value = |row: &GemAssetItemRow| match &row.trailing {
            GemAssetItemTrailing::Value { value, extra } => (value.clone(), extra.clone()),
            other => panic!("a wallet row shows its balance, got {other:?}"),
        };
        let number = |text: &GemRowText| match &text.text {
            GemLocalizedText::Number { number } => number.clone(),
            other => panic!("expected a number, got {other:?}"),
        };
        let held = Balance {
            staked: 2_000_000u32.into(),
            ..Balance::coin_balance(1_000_000u32.into())
        };

        let total = row(held.clone(), GemAssetBalanceScope::Total, Some(1.0));
        let (amount, fiat) = value(&total);
        assert_eq!(number(&amount).value, 3.0);
        assert_eq!(number(&amount).unit, crate::formatted_number::GemNumberUnit::Symbol { symbol: usdc.symbol.clone() });
        assert_eq!(number(&fiat.expect("a priced balance is worth something")).value, 3.0);
        let prices = price_row(Some(1.0), Some(-2.5), Currency::USD, GemCurrencyStyle::Short);
        assert_eq!(
            (total.subtitle.clone(), total.subtitle_extra.clone()),
            (prices.price.map(GemRowText::neutral_number), prices.change.map(GemRowText::number)),
            "the row's price is the list-width one"
        );
        assert_eq!(amount.tone, GemValueTone::Plain);
        assert!(total.masks_balance, "a balance hides with the privacy toggle");

        let available = row(held.clone(), GemAssetBalanceScope::Available, Some(1.0));
        assert_eq!(number(&value(&available).0).value, 1.0, "the buy screen spends what is available, not what is staked");

        assert_eq!(value(&row(held, GemAssetBalanceScope::Total, None)).1, None, "an unpriced asset is worth nothing the row can name");

        let empty = row(Balance::coin_balance(0u32.into()), GemAssetBalanceScope::Total, Some(1.0));
        assert_eq!(value(&empty).0.tone, GemValueTone::Neutral, "an empty balance greys the row on both apps");
        assert_eq!(value(&empty).1, None);
    }

    #[test]
    fn test_a_row_trails_with_the_control_its_list_asks_for() {
        let data = |is_balance_enabled| AssetData {
            metadata: AssetMetaData { is_balance_enabled, ..AssetMetaData::mock() },
            ..AssetData::mock(Asset::mock_ethereum_usdc(), Balance::coin_balance(0u32.into()))
        };
        let row = |is_balance_enabled, trailing| asset_list_row(&data(is_balance_enabled), &Currency::USD, GemAssetBalanceScope::Total, GemAssetRowStyle { trailing, ..wallet_asset_row_style() });

        let toggle = row(false, GemAssetTrailingStyle::Toggle);
        assert_eq!(toggle.trailing, GemAssetItemTrailing::Toggle { is_on: false });
        assert!(!toggle.masks_balance, "a switch has no balance to hide");
        assert_eq!(row(true, GemAssetTrailingStyle::Toggle).trailing, GemAssetItemTrailing::Toggle { is_on: true });
        assert_eq!(row(true, GemAssetTrailingStyle::Copy).trailing, GemAssetItemTrailing::Copy);
        assert_eq!(row(true, GemAssetTrailingStyle::None).trailing, GemAssetItemTrailing::None);
    }

    #[test]
    fn test_a_row_titled_by_its_network_reads_the_network_not_the_coin() {
        let style = |title| GemAssetRowStyle {
            title,
            shows_symbol: true,
            subtitle: GemAssetSubtitleStyle::Network,
            trailing: GemAssetTrailingStyle::Balance,
        };
        let ton = Asset::from_chain(Chain::Ton);

        assert_eq!(asset_row_text(&ton, style(GemAssetTitleStyle::Network)).title, "TON");
        assert_eq!(asset_row_text(&ton, style(GemAssetTitleStyle::Asset)).title, "Gram");
        assert_eq!(asset_row_text(&ton, style(GemAssetTitleStyle::CanonicalAsset)).title, "Gram");
    }

    #[test]
    fn test_a_row_titled_by_its_network_draws_the_network_logo_not_the_coin() {
        use crate::services::assets::icon::{GemAssetIconImage, asset_icon, chain_icon};
        let icon = |chain: Chain, title| {
            let data = AssetData::mock(Asset::from_chain(chain), Balance::coin_balance(0u32.into()));
            asset_list_row(&data, &Currency::USD, GemAssetBalanceScope::Total, GemAssetRowStyle { title, ..wallet_asset_row_style() }).icon
        };

        assert_eq!(icon(Chain::Arc, GemAssetTitleStyle::Network), chain_icon(Chain::Arc), "Arc pays fees in USDC but its network row shows Arc");
        assert_eq!(icon(Chain::Base, GemAssetTitleStyle::Network).image, GemAssetIconImage::Local { chain: Chain::Base }, "an Ethereum layer 2 shows its own logo");
        assert_eq!(icon(Chain::Arc, GemAssetTitleStyle::CanonicalAsset), asset_icon(&AssetId::from_chain(Chain::Arc)), "an asset row keeps the coin");
    }

    #[test]
    fn test_a_row_shows_the_symbol_only_when_it_adds_to_the_title_it_shows() {
        let style = |shows_symbol, title| GemAssetRowStyle {
            title,
            shows_symbol,
            subtitle: GemAssetSubtitleStyle::Network,
            trailing: GemAssetTrailingStyle::Balance,
        };
        let usdc = Asset::new(AssetId::from_token(Chain::Ethereum, "0xusdc"), "USDC".into(), "USDC".into(), 6, primitives::AssetType::ERC20);
        let ethereum = Asset::from_chain(Chain::Ethereum);

        assert_eq!(asset_row_text(&usdc, style(true, GemAssetTitleStyle::Asset)).symbol, None, "a name that already is the symbol is not repeated");
        assert_eq!(asset_row_text(&ethereum, style(true, GemAssetTitleStyle::Asset)).symbol.as_deref(), Some("ETH"));
        assert_eq!(asset_row_text(&ethereum, style(false, GemAssetTitleStyle::Asset)).symbol, None);
        assert_eq!(
            asset_row_text(&usdc, style(true, GemAssetTitleStyle::Network)).symbol.as_deref(),
            Some("USDC"),
            "the title the row shows is what the symbol would repeat"
        );
    }

    #[test]
    fn test_a_row_names_its_network_underneath_only_for_a_token() {
        let style = |subtitle| GemAssetRowStyle {
            title: GemAssetTitleStyle::Asset,
            shows_symbol: false,
            subtitle,
            trailing: GemAssetTrailingStyle::Balance,
        };
        let usdc = Asset::new(AssetId::from_token(Chain::Ethereum, "0xusdc"), "USDC".into(), "USDC".into(), 6, primitives::AssetType::ERC20);

        assert_eq!(asset_row_text(&usdc, style(GemAssetSubtitleStyle::Network)).network.as_deref(), Some("Ethereum"));
        assert_eq!(asset_row_text(&usdc, style(GemAssetSubtitleStyle::Price)).network, None);
        assert_eq!(
            asset_row_text(&Asset::from_chain(Chain::Ethereum), style(GemAssetSubtitleStyle::Network)).network,
            None,
            "a coin's row already names its network"
        );
    }

    #[test]
    fn test_asset_menu_offers_pin_always_and_the_rest_only_when_they_apply() {
        let input = GemAssetMenuInput {
            is_pinned: false,
            is_balance_enabled: false,
            address: "0xabc".to_string(),
            offers_hide: true,
            offers_add_to_wallet: true,
        };
        let actions = |input: &GemAssetMenuInput| menu_rows(input).into_iter().map(|row| row.action).collect::<Vec<_>>();

        assert_eq!(
            actions(&input),
            vec![
                GemAssetMenuAction::Pin { is_pinned: false },
                GemAssetMenuAction::Hide,
                GemAssetMenuAction::AddToWallet,
                GemAssetMenuAction::CopyAddress { address: "0xabc".to_string() },
            ]
        );
        assert_eq!(
            actions(&GemAssetMenuInput { is_balance_enabled: true, ..input.clone() }),
            vec![GemAssetMenuAction::Pin { is_pinned: false }, GemAssetMenuAction::Hide, GemAssetMenuAction::CopyAddress { address: "0xabc".to_string() },],
            "an asset already in the wallet cannot be added again"
        );
        assert_eq!(
            actions(&GemAssetMenuInput {
                address: String::new(),
                offers_hide: false,
                offers_add_to_wallet: false,
                ..input
            }),
            vec![GemAssetMenuAction::Pin { is_pinned: false }],
            "there is nothing to copy without an address"
        );
    }

    #[test]
    fn test_each_menu_row_shows_the_icon_for_what_it_does() {
        let input = GemAssetMenuInput {
            is_pinned: true,
            is_balance_enabled: false,
            address: "0xabc".to_string(),
            offers_hide: true,
            offers_add_to_wallet: true,
        };

        assert_eq!(
            menu_rows(&input).into_iter().map(|row| row.icon).collect::<Vec<_>>(),
            vec![GemAssetMenuIcon::Unpin, GemAssetMenuIcon::Hide, GemAssetMenuIcon::AddToWallet, GemAssetMenuIcon::Copy],
            "a pinned asset offers to unpin"
        );
        assert_eq!(menu_rows(&GemAssetMenuInput { is_pinned: false, ..input })[0].icon, GemAssetMenuIcon::Pin);
    }
    use super::*;
    use crate::services::assets::model::GemHeaderButtonKind;
    use crate::services::price_alert::rules::GemPriceAlertToggle;
    use crate::services::search::GemSearchScope;
    use swapper::AssetList as SwapAssetList;

    #[test]
    fn test_each_select_flow_decides_its_row_action_and_recent_activity() {
        let row = |select_type: GemSelectAssetType| (select_type.flow().row_action, select_type.flow().action);
        assert_eq!(row(GemSelectAssetType::Send), (GemSelectRowAction::Navigate, Some(GemAssetAction::Send)));
        assert_eq!(row(GemSelectAssetType::Receive), (GemSelectRowAction::Navigate, Some(GemAssetAction::Receive)));
        assert_eq!(row(GemSelectAssetType::ReceiveCollection), (GemSelectRowAction::Navigate, Some(GemAssetAction::Receive)));
        assert_eq!(row(GemSelectAssetType::Buy), (GemSelectRowAction::Navigate, Some(GemAssetAction::Buy)));
        assert_eq!(row(GemSelectAssetType::SwapPay), (GemSelectRowAction::Select, Some(GemAssetAction::SwapPay)));
        assert_eq!(row(GemSelectAssetType::SwapReceive { pay_asset_id: None }), (GemSelectRowAction::Select, Some(GemAssetAction::SwapReceive)));
        assert_eq!(row(GemSelectAssetType::Payment { asset_ids: vec![] }), (GemSelectRowAction::Select, None));
        assert_eq!(row(GemSelectAssetType::Manage), (GemSelectRowAction::Toggle, None));
        assert_eq!(row(GemSelectAssetType::PriceAlert), (GemSelectRowAction::Select, None));
        assert_eq!(row(GemSelectAssetType::Deposit), (GemSelectRowAction::Navigate, None));
        assert_eq!(row(GemSelectAssetType::Withdraw), (GemSelectRowAction::Navigate, None));
        assert_eq!(row(GemSelectAssetType::WalletSearch), (GemSelectRowAction::Navigate, Some(GemAssetAction::Open)));
        assert_eq!(row(GemSelectAssetType::WalletSearchResults), (GemSelectRowAction::Navigate, Some(GemAssetAction::Open)));
    }

    #[test]
    fn test_the_wallet_list_row_names_a_native_asset_by_its_chain_and_hides_the_symbol() {
        let row = wallet_asset_row_style();
        assert_eq!(row.title, GemAssetTitleStyle::CanonicalAsset);
        assert!(!row.shows_symbol, "the wallet list repeats no symbol beside the name");
        assert_eq!((row.subtitle, row.trailing), (GemAssetSubtitleStyle::Price, GemAssetTrailingStyle::Balance));
    }

    #[test]
    fn test_each_select_flow_shows_the_row_both_apps_draw() {
        let row = |select_type: GemSelectAssetType| {
            let row = select_type.flow().row_style;
            (row.title, row.shows_symbol, row.subtitle, row.trailing)
        };
        let balance = (GemAssetTitleStyle::CanonicalAsset, false, GemAssetSubtitleStyle::Network, GemAssetTrailingStyle::Balance);
        for select_type in [
            GemSelectAssetType::Send,
            GemSelectAssetType::Buy,
            GemSelectAssetType::SwapPay,
            GemSelectAssetType::SwapReceive { pay_asset_id: None },
            GemSelectAssetType::Deposit,
            GemSelectAssetType::Withdraw,
        ] {
            assert_eq!(row(select_type), balance);
        }
        assert_eq!(row(GemSelectAssetType::Receive), (GemAssetTitleStyle::CanonicalAsset, true, GemAssetSubtitleStyle::Network, GemAssetTrailingStyle::Copy));
        assert_eq!(row(GemSelectAssetType::ReceiveCollection), (GemAssetTitleStyle::Network, false, GemAssetSubtitleStyle::Network, GemAssetTrailingStyle::Copy));
        assert_eq!(row(GemSelectAssetType::Manage), (GemAssetTitleStyle::CanonicalAsset, true, GemAssetSubtitleStyle::Network, GemAssetTrailingStyle::Toggle));
        assert_eq!(row(GemSelectAssetType::PriceAlert), (GemAssetTitleStyle::CanonicalAsset, true, GemAssetSubtitleStyle::Price, GemAssetTrailingStyle::None));
        let search = (GemAssetTitleStyle::Asset, false, GemAssetSubtitleStyle::Price, GemAssetTrailingStyle::Balance);
        assert_eq!(row(GemSelectAssetType::WalletSearch), search);
        assert_eq!(row(GemSelectAssetType::WalletSearchResults), search);
    }

    #[test]
    fn test_each_select_flow_enables_only_its_capabilities() {
        let enabled = |select_type: GemSelectAssetType| {
            let flow = select_type.flow();
            [
                ("network_search", flow.network_search),
                ("chain_filter", flow.chain_filter),
                ("recents", flow.recents),
                ("popular_section", flow.popular_section),
                ("balance_filter", flow.balance_filter),
                ("add_custom_token", flow.add_custom_token),
                ("display_asset", flow.display_asset.is_some()),
            ]
            .into_iter()
            .filter_map(|(name, on)| on.then_some(name))
            .collect::<Vec<_>>()
        };
        assert_eq!(enabled(GemSelectAssetType::Send), ["chain_filter", "recents"]);
        assert_eq!(enabled(GemSelectAssetType::Receive), ["network_search", "chain_filter", "recents"]);
        assert_eq!(enabled(GemSelectAssetType::ReceiveCollection), ["network_search", "recents"]);
        assert_eq!(enabled(GemSelectAssetType::Buy), ["network_search", "chain_filter", "recents", "popular_section"]);
        assert_eq!(enabled(GemSelectAssetType::SwapPay), ["chain_filter", "recents"]);
        assert_eq!(enabled(GemSelectAssetType::SwapReceive { pay_asset_id: None }), ["network_search", "chain_filter", "recents"]);
        assert!(enabled(GemSelectAssetType::Payment { asset_ids: vec![] }).is_empty());
        assert_eq!(enabled(GemSelectAssetType::Manage), ["network_search", "chain_filter", "balance_filter", "add_custom_token"]);
        assert_eq!(enabled(GemSelectAssetType::PriceAlert), ["network_search", "chain_filter", "popular_section"]);
        assert!(enabled(GemSelectAssetType::Deposit).is_empty());
        assert_eq!(enabled(GemSelectAssetType::Withdraw), ["display_asset"]);
        assert_eq!(enabled(GemSelectAssetType::WalletSearch), ["network_search", "recents", "add_custom_token"]);
        assert!(enabled(GemSelectAssetType::WalletSearchResults).is_empty());
    }

    #[test]
    fn test_each_select_flow_lists_the_rows_its_action_can_offer() {
        let rows = |select_type: GemSelectAssetType| (select_type.flow().scope, select_type.flow().filters);
        assert_eq!(rows(GemSelectAssetType::Send), (GemSelectAssetScope::Wallet, vec![GemAssetFilter::Enabled, GemAssetFilter::HasBalance]));
        assert_eq!(rows(GemSelectAssetType::Receive), (GemSelectAssetScope::Wallet, vec![GemAssetFilter::Enabled]));
        let (_, collection_filters) = rows(GemSelectAssetType::ReceiveCollection);
        assert_eq!(collection_filters[0], GemAssetFilter::Enabled);
        let GemAssetFilter::ChainsOrAssetIds {
            chains: collection_chains,
            asset_ids: collection_assets,
        } = &collection_filters[1]
        else {
            panic!("receive collection lists the NFT chains' native assets");
        };
        assert!(collection_chains.is_empty());
        assert!(collection_assets.contains(&AssetId::from_chain(Chain::Ethereum)));
        assert!(!collection_assets.contains(&AssetId::from_chain(Chain::Bitcoin)));
        assert!(collection_assets.iter().all(AssetId::is_native));
        assert_eq!(rows(GemSelectAssetType::Buy), (GemSelectAssetScope::Wallet, vec![GemAssetFilter::Enabled, GemAssetFilter::Buyable]));
        assert_eq!(
            rows(GemSelectAssetType::SwapPay),
            (GemSelectAssetScope::Wallet, vec![GemAssetFilter::Enabled, GemAssetFilter::Swappable, GemAssetFilter::HasAvailableBalance])
        );
        assert_eq!(
            rows(GemSelectAssetType::SwapReceive { pay_asset_id: None }),
            (GemSelectAssetScope::Wallet, vec![GemAssetFilter::Enabled, GemAssetFilter::Swappable])
        );
        assert_eq!(rows(GemSelectAssetType::Manage), (GemSelectAssetScope::Wallet, vec![GemAssetFilter::Enabled]));
        assert_eq!(rows(GemSelectAssetType::PriceAlert), (GemSelectAssetScope::AllAssets, vec![GemAssetFilter::Enabled]));
        assert_eq!(
            rows(GemSelectAssetType::Deposit),
            (
                GemSelectAssetScope::Wallet,
                vec![
                    GemAssetFilter::HasAvailableBalance,
                    GemAssetFilter::ChainsOrAssetIds {
                        chains: Vec::new(),
                        asset_ids: vec![AssetId::from_token(Chain::Arbitrum, "0xaf88d065e77c8cC2239327C5EDb3A432268e5831")]
                    }
                ]
            )
        );
        assert_eq!(
            rows(GemSelectAssetType::Withdraw),
            (
                GemSelectAssetScope::Wallet,
                vec![GemAssetFilter::ChainsOrAssetIds {
                    chains: Vec::new(),
                    asset_ids: vec![HYPERCORE_PERPETUAL_USDC.id.clone()]
                }]
            )
        );
        assert_eq!(rows(GemSelectAssetType::WalletSearch), (GemSelectAssetScope::Wallet, Vec::new()));
        assert_eq!(rows(GemSelectAssetType::WalletSearchResults), (GemSelectAssetScope::Wallet, Vec::new()));
    }

    #[test]
    fn test_swap_receive_lists_the_pay_assets_swap_universe() {
        let pay_asset_id = AssetId::from_chain(Chain::Ethereum);
        let universe = SwapAssetList {
            chains: vec![Chain::Solana],
            asset_ids: vec![AssetId::from_token(Chain::SmartChain, "0x123")],
        };

        let flow = select_asset_flow(GemSelectAssetType::SwapReceive { pay_asset_id: Some(pay_asset_id) }, Some(GemAssetFilter::from(universe.clone())));

        assert_eq!(
            flow.filters,
            vec![
                GemAssetFilter::Enabled,
                GemAssetFilter::Swappable,
                GemAssetFilter::ChainsOrAssetIds {
                    chains: universe.chains,
                    asset_ids: universe.asset_ids,
                },
            ]
        );
    }

    #[test]
    fn test_a_fee_reads_in_its_asset_and_in_fiat_when_priced() {
        let eth = Asset::from_chain(Chain::Ethereum);
        let fee = num_bigint::BigInt::from(10u64.pow(15));

        let priced = fee_amount(&eth, &fee, Some(2000.0), Currency::USD);
        assert_eq!(priced.amount.value, 0.001);
        assert_eq!(priced.fiat.map(|fiat| fiat.value), Some(2.0));
        assert_eq!(fee_amount(&eth, &fee, None, Currency::USD).fiat, None);
    }

    #[test]
    fn test_the_network_screen_lists_the_chain_tokens_without_its_coin() {
        let coin = AssetId::from_chain(Chain::Ethereum);
        let usdc = Asset::mock_ethereum_usdc().id;
        let pinned = AssetId::from_token(Chain::Ethereum, "0xpinned");
        let hidden = AssetId::from_token(Chain::Ethereum, "0xhidden");

        let ids = network_asset_sections(vec![coin.clone(), usdc.clone(), pinned.clone()], &[coin.clone(), pinned.clone()], vec![coin, hidden.clone()]);

        assert_eq!((ids.pinned, ids.unpinned, ids.hidden), (vec![pinned], vec![usdc], vec![hidden]));
        assert!(ids.sections.shows_pinned && ids.sections.shows_unpinned && ids.sections.shows_hidden);
        assert_eq!(ids.sections.phase, GemListPhase::Rows);
    }

    #[test]
    fn test_network_assets_are_empty_only_when_every_section_is() {
        let token = AssetId::from_token(Chain::Ethereum, "0xtoken");

        let empty = GemListPhase::Empty {
            state: screen_empty_state(GemEmptyStateKind::NetworkAssets, false, &[GemEmptyStateAction::ManageTokenList]),
        };
        assert_eq!(network_asset_sections(vec![], &[], vec![]).sections.phase, empty);
        assert_eq!(network_asset_sections(vec![AssetId::from_chain(Chain::Ethereum)], &[], vec![]).sections.phase, empty, "the coin alone leaves the screen empty");
        let hidden_only = network_asset_sections(vec![], &[], vec![token]).sections;
        assert!(hidden_only.shows_hidden && !hidden_only.shows_pinned && !hidden_only.shows_unpinned);
        assert_eq!(hidden_only.phase, GemListPhase::Rows);
    }

    #[test]
    fn test_a_popular_asset_leaves_the_plain_bucket_and_a_pinned_one_wins_over_both() {
        let ids = vec![Chain::Bitcoin.as_asset_id(), Chain::Ethereum.as_asset_id(), Chain::Solana.as_asset_id()];
        let popular = vec![Chain::Ethereum.as_asset_id()];

        let shown = asset_sections(ids.clone(), vec![Chain::Bitcoin.as_asset_id()], true, popular.clone());
        assert_eq!(shown.pinned, vec![Chain::Bitcoin.as_asset_id()]);
        assert_eq!(shown.popular, vec![Chain::Ethereum.as_asset_id()]);
        assert_eq!(shown.assets, vec![Chain::Solana.as_asset_id()]);

        let hidden = asset_sections(ids, vec![], false, popular);
        assert!(hidden.popular.is_empty());
        assert_eq!(hidden.assets.len(), 3);
    }

    #[test]
    fn test_asset_sections_list_popular_then_pinned_then_the_rest_and_skip_empty_ones() {
        use crate::services::assets::model::GemAssetSectionKind;

        let ids = vec![Chain::Bitcoin.as_asset_id(), Chain::Ethereum.as_asset_id(), Chain::Solana.as_asset_id()];
        let kinds = |pinned: Vec<AssetId>, shows_popular: bool| {
            asset_sections(ids.clone(), pinned, shows_popular, vec![Chain::Ethereum.as_asset_id()])
                .sections()
                .into_iter()
                .map(|section| section.kind)
                .collect::<Vec<_>>()
        };

        assert_eq!(kinds(vec![Chain::Bitcoin.as_asset_id()], true), vec![GemAssetSectionKind::Popular, GemAssetSectionKind::Pinned, GemAssetSectionKind::Assets]);
        assert_eq!(kinds(vec![], false), vec![GemAssetSectionKind::Assets], "an empty section has no header to show");
    }

    #[test]
    fn test_the_search_screen_shows_results_whenever_any_section_has_something() {
        let empty = WalletSearchCounts {
            recents: 0,
            pinned_assets: 0,
            assets: 0,
            pinned_perpetuals: 0,
            perpetuals: 0,
            lists: 0,
            nfts: 0,
        };

        assert_eq!(wallet_search_state(&empty, false).phase, GemSelectAssetState::Empty);
        assert_eq!(wallet_search_state(&empty, true).phase, GemSelectAssetState::Loading);
        assert_eq!(
            wallet_search_state(&WalletSearchCounts { nfts: 1, ..empty }, true).phase,
            GemSelectAssetState::Idle,
            "a section with results is not a loading screen"
        );
        assert_eq!(wallet_search_state(&WalletSearchCounts { recents: 2, ..empty }, false).phase, GemSelectAssetState::Idle);
        for counts in [
            WalletSearchCounts { lists: 1, ..empty },
            WalletSearchCounts { assets: 1, ..empty },
            WalletSearchCounts { pinned_assets: 1, ..empty },
            WalletSearchCounts { pinned_perpetuals: 1, ..empty },
            WalletSearchCounts { perpetuals: 1, ..empty },
        ] {
            assert_eq!(wallet_search_state(&counts, false).phase, GemSelectAssetState::Idle, "every section keeps the empty state away");
        }
    }

    #[test]
    fn test_a_section_shows_exactly_when_it_counted_something() {
        let counts = WalletSearchCounts {
            recents: 0,
            pinned_assets: 0,
            assets: 3,
            pinned_perpetuals: 2,
            perpetuals: 0,
            lists: 1,
            nfts: 0,
        };
        let state = wallet_search_state(&counts, false);

        assert!(state.shows_assets && state.shows_lists && state.shows_pinned_perpetuals);
        assert!(state.shows_pinned, "a pinned perpetual alone still opens the pinned section");
        assert!(!state.shows_recents && !state.shows_perpetuals && !state.shows_nfts);
    }

    fn search_input(query: &str) -> GemWalletSearchInput {
        GemWalletSearchInput {
            wallet: Wallet::mock(),
            query: query.to_string(),
            is_loading: false,
            recents: 0,
            asset_ids: Vec::new(),
            pinned_asset_ids: Vec::new(),
            perpetuals: Vec::new(),
            lists: Vec::new(),
            collections: Vec::new(),
        }
    }

    fn token_ids(count: usize) -> Vec<AssetId> {
        (0..count).map(|index| AssetId::from_token(Chain::Ethereum, &format!("0x{index}"))).collect()
    }

    fn perpetual(name: &str, is_pinned: bool) -> primitives::perpetual::PerpetualData {
        primitives::perpetual::PerpetualData {
            perpetual: primitives::Perpetual {
                id: primitives::PerpetualId::new(primitives::PerpetualProvider::Hypercore, name),
                name: name.to_string(),
                ..primitives::Perpetual::mock()
            },
            asset: Asset::mock(),
            metadata: primitives::PerpetualMetadata { is_pinned },
        }
    }

    fn perpetual_names(items: &[crate::services::perpetual::model::GemPerpetualMarketItem]) -> Vec<&str> {
        items.iter().map(|item| item.data.perpetual.name.as_str()).collect()
    }

    #[test]
    fn test_the_wallet_search_lists_pinned_assets_in_full_and_previews_the_rest() {
        let ids = token_ids(14);
        let view = wallet_search_view(
            GemWalletSearchInput {
                asset_ids: ids.clone(),
                pinned_asset_ids: vec![ids[5].clone()],
                ..search_input("")
            },
            false,
            false,
            false,
        );

        assert_eq!(view.pinned_asset_ids, vec![ids[5].clone()]);
        assert_eq!(view.asset_ids.len(), 12, "the preview shows the initial limit");
        assert!(!view.asset_ids.contains(&ids[5]), "a pinned asset is not repeated in the preview");
        assert!(view.state.shows_pinned && view.state.shows_assets);
    }

    #[test]
    fn test_pinned_rows_in_a_full_window_still_offer_more() {
        let view = |query: &str, rows: usize, pinned: usize| {
            let ids = token_ids(rows);
            wallet_search_view(
                GemWalletSearchInput {
                    asset_ids: ids.clone(),
                    pinned_asset_ids: ids.into_iter().take(pinned).collect(),
                    ..search_input(query)
                },
                false,
                false,
                false,
            )
        };

        for query in ["", "usd"] {
            let limit = wallet_search_limits(query).window;
            assert!(view(query, limit, 0).has_more_assets, "a full window offers more");
            assert!(view(query, limit, 1).has_more_assets, "a pinned row shares the window, so a full window still offers more");
            assert!(view(query, limit, limit).has_more_assets, "a window full of pinned rows can hide the rest");
            assert!(!view(query, limit - 1, 2).has_more_assets, "a window the store could not fill has nothing more");
        }
    }

    #[test]
    fn test_the_wallet_search_hides_what_the_wallet_cannot_show() {
        let input = GemWalletSearchInput {
            recents: 2,
            perpetuals: vec![perpetual("BTC", true), perpetual("ETH", false)],
            ..search_input("")
        };

        let hidden = wallet_search_view(input.clone(), false, false, true);
        assert!(!hidden.state.shows_recents && !hidden.state.shows_perpetuals && !hidden.state.shows_pinned);
        assert!(hidden.pinned_perpetuals.is_empty() && hidden.perpetuals.is_empty());
        assert_eq!(hidden.state.phase, GemSelectAssetState::Empty);
        assert_eq!(hidden.empty_state.actions, vec![GemEmptyStateAction::AddCustomToken]);

        let shown = wallet_search_view(input, true, true, false);
        assert!(shown.state.shows_recents && shown.state.shows_perpetuals && shown.state.shows_pinned_perpetuals);
        assert_eq!(perpetual_names(&shown.pinned_perpetuals), vec!["BTC"]);
        assert_eq!(perpetual_names(&shown.perpetuals), vec!["ETH"]);
        assert!(shown.empty_state.actions.is_empty(), "a wallet that cannot add a token is not offered one");
    }

    #[test]
    fn test_the_wallet_search_previews_perpetuals_and_collections() {
        let perpetuals = ["A", "B", "C", "D"].map(|name| perpetual(name, false)).to_vec();
        let collections = ["Punks", "Punk Apes", "Punk Cats", "Punk Dogs"]
            .map(|name| primitives::NFTData::mock_with(name, primitives::VerificationStatus::Verified, 2))
            .to_vec();
        let input = GemWalletSearchInput {
            perpetuals,
            collections,
            ..search_input("punk")
        };

        let view = wallet_search_view(input.clone(), false, true, false);
        assert_eq!(perpetual_names(&view.perpetuals), vec!["A", "B", "C"]);
        assert!(view.has_more_perpetuals);
        assert_eq!(view.nfts.len(), 3);
        assert!(view.has_more_nfts);

        let browsing = wallet_search_view(GemWalletSearchInput { query: " ".to_string(), ..input }, false, true, false);
        assert!(browsing.nfts.is_empty() && !browsing.state.shows_nfts, "collections are searched only for a typed query");
    }

    #[test]
    fn test_a_matching_list_alone_is_a_result() {
        let list = primitives::AssetList {
            id: "stocks".to_string(),
            name: "Stocks".to_string(),
            count: 2,
        };
        let view = wallet_search_view(
            GemWalletSearchInput {
                lists: vec![list.clone()],
                ..search_input("")
            },
            false,
            false,
            false,
        );

        assert_eq!(view.lists, vec![GemSearchListRow::new(list)]);
        assert!(view.state.shows_lists);
        assert_eq!(view.state.phase, GemSelectAssetState::Idle);
    }

    #[test]
    fn test_search_results_list_perpetuals_only_for_a_list_the_wallet_can_trade() {
        let list = GemSearchScope::List { id: "trending".to_string() };
        let input = |scope: GemSearchScope| GemWalletSearchResultsInput {
            wallet: Wallet::mock(),
            scope,
            is_loading: false,
            asset_ids: Vec::new(),
            pinned_asset_ids: Vec::new(),
            perpetuals: vec![perpetual("BTC", true), perpetual("ETH", false)],
        };

        let listed = wallet_search_results_view(input(list.clone()), true);
        assert_eq!(perpetual_names(&listed.perpetuals), vec!["BTC", "ETH"], "a pinned perpetual stays in the list result");
        assert!(listed.state.shows_perpetuals && !listed.state.shows_pinned);

        assert!(wallet_search_results_view(input(list), false).perpetuals.is_empty());
        let typed = wallet_search_results_view(input(GemSearchScope::All), true);
        assert!(typed.perpetuals.is_empty() && !typed.state.shows_perpetuals);
        assert_eq!(typed.state.phase, GemSelectAssetState::Empty);
    }

    #[test]
    fn test_search_results_split_pinned_assets_and_show_them_all() {
        let ids = token_ids(30);
        let view = wallet_search_results_view(
            GemWalletSearchResultsInput {
                wallet: Wallet::mock(),
                scope: GemSearchScope::All,
                is_loading: true,
                asset_ids: ids.clone(),
                pinned_asset_ids: vec![ids[0].clone()],
                perpetuals: Vec::new(),
            },
            true,
        );

        assert_eq!(view.pinned_asset_ids, vec![ids[0].clone()]);
        assert_eq!(view.asset_ids.len(), 29);
        assert_eq!(view.state.phase, GemSelectAssetState::Idle, "rows already shown are not replaced by a loading screen");
    }

    #[test]
    fn test_wallet_search_limits_widen_while_searching_and_load_one_more_than_shown() {
        assert_eq!(wallet_search_limits("  "), GemWalletSearchLimits { window: 13, results: 100 });
        assert_eq!(wallet_search_limits("btc"), GemWalletSearchLimits { window: 26, results: 100 });
    }

    #[test]
    fn test_bitcoin_links_to_lightning_only_with_a_lightning_account() {
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let lightning = Wallet::mock_with_chains(&[Chain::Bitcoin, Chain::Lightning]);

        assert_eq!(related_asset(&bitcoin, &lightning), Some(Asset::from_chain(Chain::Lightning)));
        assert_eq!(related_asset(&bitcoin, &Wallet::mock_with_chains(&[Chain::Bitcoin])), None);
        assert_eq!(related_asset(&AssetId::from_chain(Chain::Ethereum), &lightning), None);
    }

    #[test]
    fn test_network_destination_opens_the_native_asset_or_the_chain_list() {
        let ethereum = Chain::Ethereum;
        assert_eq!(network_destination(&Asset::mock_ethereum_usdc().id), Some(GemAssetNetworkDestination::Asset { asset: Asset::from_chain(ethereum) }));
        assert_eq!(network_destination(&AssetId::from_token(Chain::Tempo, "0x1")), Some(GemAssetNetworkDestination::Assets { chain: Chain::Tempo }));
        assert_eq!(network_destination(&AssetId::from_chain(ethereum)), Some(GemAssetNetworkDestination::Assets { chain: ethereum }));
        assert_eq!(network_destination(&AssetId::from_chain(Chain::Bitcoin)), None);
    }

    #[test]
    fn test_verification_status_rows_unverified_tokens_only() {
        let token = Asset::mock_ethereum_usdc();
        assert_eq!(
            verification_row(&token, 10),
            Some(GemListRow::Verification {
                title: GemListRowTitle::Status,
                status: VerificationStatus::Unverified,
                info: Some(GemInfoTopic::AssetStatus {
                    status: VerificationStatus::Unverified
                }),
            })
        );
        assert_eq!(verification_row(&token, 3), None);
        assert_eq!(verification_row(&token, 20), None);
        assert_eq!(verification_row(&Asset::mock(), 10), None);
        assert_eq!(verification_status(&token, 3), Some(VerificationStatus::Suspicious));
    }

    #[test]
    fn test_default_token_chain_prefers_ethereum_then_first() {
        assert_eq!(default_token_chain(&[Chain::Solana, Chain::Ethereum]), Some(Chain::Ethereum));
        assert_eq!(default_token_chain(&[Chain::Solana, Chain::Tron]), Some(Chain::Solana));
        assert_eq!(default_token_chain(&[]), None);
    }

    #[test]
    fn test_token_chains_keeps_token_networks_by_rank() {
        let multicoin = Wallet::mock_with_chains(&[Chain::Bitcoin, Chain::Doge, Chain::Near, Chain::Xrp, Chain::Ethereum, Chain::Near]);
        assert_eq!(token_chains(&multicoin), vec![Chain::Ethereum, Chain::Xrp, Chain::Near]);
        assert!(token_chains(&Wallet::mock_with_type(WalletType::Single, &[Chain::Bitcoin])).is_empty());
    }

    #[test]
    fn test_popular_asset_ids_are_distinct_native_assets() {
        let ids = popular_asset_ids();

        assert!(!ids.is_empty());
        assert!(ids.iter().all(|id| id.is_native() && id.chain.has_native_asset()));
        assert_eq!(unique(ids.clone()).len(), ids.len());
        assert_eq!(ids.first(), Some(&AssetId::from_chain(Chain::Bitcoin)));
    }

    #[test]
    fn test_can_open_requires_account_and_native_asset() {
        let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Tempo]);
        assert!(can_open(&wallet, &AssetId::from_chain(Chain::Ethereum)));
        assert!(can_open(&wallet, &AssetId::from(Chain::Ethereum, Some("0xdac17f958d2ee523a2206206994597c13d831ec7".to_string()))));
        assert!(!can_open(&wallet, &AssetId::from_chain(Chain::Bitcoin)));
        assert!(!can_open(&wallet, &AssetId::from_chain(Chain::Tempo)));
        assert!(can_open(&wallet, &AssetId::from(Chain::Tempo, Some("0x20c000000000000000000000c48d6a3bd5b7b0c2".to_string()))));
    }

    #[test]
    fn test_default_assets_and_missing() {
        let assets = default_assets();
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let tron_usdt = wallet_default_assets(Chain::Tron)[0].id.clone();
        assert!(assets.iter().any(|asset| asset.asset.id == bitcoin));
        assert!(assets.iter().any(|asset| asset.asset.id == tron_usdt));

        let missing = missing_assets(assets.clone(), vec![bitcoin.clone()]);
        assert_eq!(missing.len(), assets.len() - 1);
        assert!(!missing.iter().any(|asset| asset.asset.id == bitcoin));
    }

    #[test]
    fn test_stored_assets_take_stake_and_swap_from_their_chain() {
        let solana = default_asset_basic(Asset::from_chain(Chain::Solana));
        let bitcoin = default_asset_basic(Asset::from_chain(Chain::Bitcoin));
        let stored = [
            AssetBasic {
                properties: AssetProperties {
                    is_stakeable: false,
                    is_swapable: false,
                    is_buyable: true,
                    ..solana.properties.clone()
                },
                ..solana
            },
            AssetBasic {
                properties: AssetProperties {
                    is_stakeable: true,
                    is_swapable: false,
                    ..bitcoin.properties.clone()
                },
                ..bitcoin
            },
        ];

        let flags: Vec<_> = with_chain_flags(&stored)
            .into_iter()
            .map(|basic| (basic.properties.is_stakeable, basic.properties.is_swapable, basic.properties.is_buyable))
            .collect();

        assert_eq!(flags, vec![(true, true, true), (false, true, false)], "stake and swap follow the chain, everything else stays as stored");
    }
    use primitives::{Balance, DateTime, Price, PriceProvider};
    use primitives::{Chain, PriceAlertDirection, WalletType, currency::Currency};

    #[test]
    fn test_default_asset_basic_uses_default_rank_and_properties() {
        let native = default_asset_basic(Asset::from_chain(Chain::Ethereum));
        let token = default_asset_basic(Asset::mock_erc20());

        assert_eq!(native.score.rank, Chain::Ethereum.rank());
        assert!(native.score.rank > token.score.rank);
        assert!(native.properties.is_enabled);
        assert!(native.price.is_none());
    }

    #[test]
    fn test_asset_prices_skip_assets_without_price() {
        let priced = AssetBasic::mock_with_price(Chain::Ethereum, 2.0, 1.5);

        let prices = asset_prices(&[priced, Asset::from_chain(Chain::Bitcoin).as_basic_primitive()]);

        assert_eq!(prices.len(), 1);
        assert_eq!((prices[0].asset_id.chain, prices[0].price, prices[0].price_change_percentage_24h), (Chain::Ethereum, 2.0, 1.5));
    }

    #[test]
    fn test_merge_assets_keeps_the_backend_copy_of_a_token() {
        let merged = merge_assets(
            vec![
                default_asset_basic(Asset::from_chain(Chain::Ethereum)),
                AssetBasic {
                    score: AssetScore::new(34),
                    ..default_asset_basic(Asset::mock_erc20())
                },
            ],
            vec![
                AssetBasic {
                    score: AssetScore::new(15),
                    ..default_asset_basic(Asset::mock_erc20())
                },
                default_asset_basic(Asset::from_chain(Chain::Solana)),
            ],
        );

        assert_eq!(merged.iter().map(|asset| asset.score.rank).collect::<Vec<_>>(), vec![Chain::Ethereum.rank(), 34, Chain::Solana.rank()]);
    }

    #[test]
    fn test_default_balances_by_wallet_type() {
        let (enabled, disabled) = default_balances(&Wallet::mock_with_chains(&[Chain::Cosmos, Chain::Ethereum, Chain::Tron]));
        assert!(disabled.contains(&AssetId::from_chain(Chain::Cosmos)));
        assert!(enabled.contains(&AssetId::from_chain(Chain::Ethereum)));
        assert!(wallet_default_assets(Chain::Tron).iter().all(|asset| enabled.contains(&asset.id)));

        let (enabled, disabled) = default_balances(&Wallet::mock_with_type(WalletType::Single, &[Chain::Cosmos]));
        assert_eq!(enabled, vec![AssetId::from_chain(Chain::Cosmos)]);
        assert!(disabled.is_empty());

        let (enabled, _) = default_balances(&Wallet::mock_with_type(WalletType::Single, &[Chain::Tempo]));
        assert!(!enabled.contains(&AssetId::from_chain(Chain::Tempo)));
        assert!(wallet_default_assets(Chain::Tempo).iter().all(|asset| enabled.contains(&asset.id)));
    }

    #[test]
    fn test_asset_list_is_outdated_only_when_the_stored_version_differs() {
        assert!(is_asset_list_outdated(None, 7));
        assert!(is_asset_list_outdated(Some("6"), 7));
        assert!(!is_asset_list_outdated(Some("7"), 7));
    }

    #[test]
    fn test_asset_ids_skips_unparsable_identifiers() {
        let ids = asset_ids(&["bitcoin".to_string(), String::new(), "ethereum_0x1234".to_string()]);

        assert_eq!(ids, vec![AssetId::from_chain(Chain::Bitcoin), AssetId::from_token(Chain::Ethereum, "0x1234")]);
    }

    fn state(wallet_type: WalletType, metadata: &AssetMetaData, banner_events: &[BannerEvent]) -> GemAssetDetailsState {
        details_state(wallet_type, metadata, banner_events, Some(&[]))
    }

    fn actions(wallet_type: WalletType, metadata: &AssetMetaData, banner_events: &[BannerEvent]) -> GemHeaderActions {
        let swap_pair = GemSwapPairSuggestion {
            pay_asset_id: AssetId::from_chain(Chain::Ethereum),
            receive_asset_id: None,
        };
        header_actions(wallet_type, &AssetId::from_chain(Chain::Bitcoin), metadata, banner_events, &swap_pair)
    }

    fn sections(asset: &Asset, metadata: &AssetMetaData, balance: &GemAssetBalance, price: Option<f64>, price_alerts: Option<&[PriceAlert]>) -> Vec<GemAssetDetailSection> {
        details_sections(DetailsSectionsInput {
            wallet_type: WalletType::Multicoin,
            asset,
            metadata,
            balance,
            price,
            price_change_percentage_24h: None,
            currency: Currency::USD,
            price_alerts,
            fee_balance_metadata: None,
            banner_events: &[],
            related_asset: None,
        })
    }

    fn section(sections: &[GemAssetDetailSection], title: GemListSectionTitle) -> Vec<Vec<GemAssetDetailRow>> {
        sections.iter().filter(|section| section.title == title).map(|section| section.rows.clone()).collect()
    }

    fn buttons(actions: &GemHeaderActions) -> Vec<GemHeaderButton> {
        match actions {
            GemHeaderActions::Buttons { buttons } => buttons.clone(),
            GemHeaderActions::WatchOnly => panic!("the header offers no buttons"),
        }
    }

    fn kinds(actions: &GemHeaderActions) -> Vec<GemHeaderButtonKind> {
        buttons(actions).into_iter().map(|button| button.kind).collect()
    }

    #[test]
    fn test_an_empty_stake_balance_shows_the_rate_it_would_earn() {
        use num_bigint::BigUint;
        use number_formatter::ValueStyle;
        let asset = Asset::from_chain(Chain::Cosmos);
        let metadata = AssetMetaData {
            is_stake_enabled: true,
            staking_apr: Some(15.81),
            ..AssetMetaData::mock()
        };
        let balance = GemAssetBalance {
            available: BigUint::from(1_500_000u32),
            ..GemAssetBalance::mock()
        };

        assert_eq!(
            balance_rows(&asset, &metadata, &balance),
            vec![GemAssetBalanceRow {
                row: GemBalanceRow::Staked { value: BigUint::ZERO },
                value: GemBalanceRowValue::Apr {
                    apr: Some(GemFormattedNumber::percentage(15.81, GemPercentageStyle::Unsigned))
                },
            }]
        );

        let staked = GemAssetBalance {
            staked: BigUint::from(2_000_000u32),
            ..balance.clone()
        };
        assert_eq!(
            balance_rows(&asset, &metadata, &staked).into_iter().map(|item| item.value).collect::<Vec<_>>(),
            vec![
                GemBalanceRowValue::Amount {
                    amount: GemFormattedNumber::amount(1.5, Some("ATOM".to_string()), ValueStyle::Auto)
                },
                GemBalanceRowValue::Amount {
                    amount: GemFormattedNumber::amount(2.0, Some("ATOM".to_string()), ValueStyle::Auto)
                },
            ]
        );
        assert_eq!(
            balance_rows(&asset, &AssetMetaData { staking_apr: None, ..metadata }, &balance)[0].value,
            GemBalanceRowValue::Apr { apr: None },
            "an unknown rate leaves the label without a number"
        );
    }

    #[test]
    fn test_details_state_shows_the_header_buttons_the_metadata_allows() {
        let tradable = AssetMetaData {
            is_buy_enabled: true,
            is_swap_enabled: true,
            ..AssetMetaData::mock()
        };
        let all = actions(WalletType::Multicoin, &tradable, &[]);
        assert_eq!(kinds(&all), vec![GemHeaderButtonKind::Send, GemHeaderButtonKind::Receive, GemHeaderButtonKind::Buy, GemHeaderButtonKind::Swap]);
        assert!(buttons(&all).iter().all(|button| button.is_enabled));
        assert_eq!(
            buttons(&all).into_iter().map(|button| button.action).collect::<Vec<_>>()[2..],
            [
                GemHeaderButtonAction::Buy {
                    asset_id: Some(AssetId::from_chain(Chain::Bitcoin))
                },
                GemHeaderButtonAction::Swap {
                    pay_asset_id: Some(AssetId::from_chain(Chain::Ethereum)),
                    receive_asset_id: None
                },
            ],
            "the buttons act on this asset and swap the suggested pair"
        );

        let transfer_only = actions(WalletType::Multicoin, &AssetMetaData::mock(), &[]);
        assert_eq!(kinds(&transfer_only), vec![GemHeaderButtonKind::Send, GemHeaderButtonKind::Receive]);
    }

    #[test]
    fn test_details_state_disables_the_buttons_behind_an_activation_or_multi_signature_banner() {
        let tradable = AssetMetaData {
            is_buy_enabled: true,
            is_swap_enabled: true,
            ..AssetMetaData::mock()
        };
        for event in [BannerEvent::ActivateAsset, BannerEvent::AccountBlockedMultiSignature] {
            let actions = actions(WalletType::Multicoin, &tradable, &[BannerEvent::Stake, event]);
            assert!(buttons(&actions).iter().all(|button| !button.is_enabled), "{event:?}");
        }
        let stake_only = actions(WalletType::Multicoin, &tradable, &[BannerEvent::Stake]);
        assert!(buttons(&stake_only).iter().all(|button| button.is_enabled));
    }

    #[test]
    fn test_details_state_offers_no_empty_state_action_behind_an_activation_or_multi_signature_banner() {
        let swappable = AssetMetaData {
            is_swap_enabled: true,
            ..AssetMetaData::mock()
        };
        let tradable = AssetMetaData { is_buy_enabled: true, ..swappable };
        for event in [BannerEvent::ActivateAsset, BannerEvent::AccountBlockedMultiSignature] {
            for metadata in [&tradable, &swappable] {
                assert_eq!(state(WalletType::Multicoin, metadata, &[event]).empty_state.actions, vec![], "{event:?} locks the empty state like the header");
            }
        }
        assert_eq!(state(WalletType::Multicoin, &tradable, &[BannerEvent::Stake]).empty_state.actions, vec![GemEmptyStateAction::Buy]);
    }

    #[test]
    fn test_details_state_hides_buttons_banners_and_earn_from_a_view_only_wallet() {
        let metadata = AssetMetaData {
            is_buy_enabled: true,
            is_swap_enabled: true,
            is_earn_enabled: true,
            ..AssetMetaData::mock()
        };
        let state = state(WalletType::View, &metadata, &[]);

        assert!(state.is_view_only);
        assert_eq!(actions(WalletType::View, &metadata, &[]), GemHeaderActions::WatchOnly);
        assert!(!state.shows_banners);
        assert!(state.empty_state.actions.is_empty());
    }

    #[test]
    fn test_details_state_shows_banners_for_every_wallet_type() {
        let metadata = AssetMetaData {
            is_buy_enabled: true,
            is_swap_enabled: true,
            is_earn_enabled: true,
            ..AssetMetaData::mock()
        };
        for wallet_type in [WalletType::Multicoin, WalletType::Single, WalletType::PrivateKey, WalletType::View] {
            for event in [BannerEvent::AccountBlockedMultiSignature, BannerEvent::SuspiciousAsset] {
                let state = state(wallet_type, &metadata, &[event]);
                assert!(state.shows_banners, "{wallet_type:?} {event:?}");
            }
            assert!(!state(wallet_type, &metadata, &[]).shows_banners);
        }
    }

    #[test]
    fn test_details_sections_offer_manage_until_the_balance_is_enabled() {
        let asset = Asset::from_chain(Chain::Ethereum);
        let balance = GemAssetBalance::mock();
        let manage = |metadata: &AssetMetaData| section(&sections(&asset, metadata, &balance, Some(1.0), Some(&[])), GemListSectionTitle::Manage);
        let link = |title: GemListRowTitle, icon: GemListRowIcon, action: GemRowAction| GemAssetDetailRow::Row {
            row: GemListRow::Link {
                title,
                value: None,
                icon,
                action: action.clone(),
            },
            action: Some(action),
        };
        let unmanaged = AssetMetaData {
            is_balance_enabled: false,
            ..AssetMetaData::mock()
        };

        assert_eq!(
            manage(&unmanaged),
            vec![vec![
                link(GemListRowTitle::Pin, GemListRowIcon::Pin, GemRowAction::Pin),
                link(GemListRowTitle::AddToWallet, GemListRowIcon::AddToWallet, GemRowAction::AddToWallet)
            ]]
        );
        assert_eq!(
            manage(&AssetMetaData { is_pinned: true, ..unmanaged })[0][0],
            link(GemListRowTitle::Unpin, GemListRowIcon::Unpin, GemRowAction::Pin),
            "pinned or not, the row toggles the pin"
        );
        assert!(manage(&AssetMetaData::mock()).is_empty());
    }

    #[test]
    fn test_details_sections_show_resources_only_where_staking_freezes() {
        let metadata = BalanceMetadata {
            votes: 0,
            energy_available: 10,
            energy_total: 20,
            bandwidth_available: 300,
            bandwidth_total: 600,
        };
        let resources = |chain: Chain, fee_balance_metadata: Option<BalanceMetadata>| {
            let sections = details_sections(DetailsSectionsInput {
                wallet_type: WalletType::Multicoin,
                asset: &Asset::from_chain(chain),
                metadata: &AssetMetaData::mock(),
                balance: &GemAssetBalance::mock(),
                price: Some(1.0),
                price_change_percentage_24h: None,
                currency: Currency::USD,
                price_alerts: Some(&[]),
                fee_balance_metadata,
                banner_events: &[],
                related_asset: None,
            });
            section(&sections, GemListSectionTitle::Resources)
        };
        let text = |title: GemListRowTitle, value: &str| GemAssetDetailRow::Row {
            row: GemListRow::Text { title, value: value.to_string() },
            action: None,
        };

        assert_eq!(
            resources(Chain::Tron, Some(metadata.clone())),
            vec![vec![text(GemListRowTitle::Energy, "10 / 20"), text(GemListRowTitle::Bandwidth, "300 / 600")]]
        );
        assert!(resources(Chain::Tron, None).is_empty(), "a resource section needs the fee asset's resources");
        assert!(resources(Chain::Cosmos, Some(metadata.clone())).is_empty());
        assert!(resources(Chain::Bitcoin, Some(metadata)).is_empty());
    }

    #[test]
    fn test_a_price_row_carries_the_quote_and_hides_one_nobody_gave() {
        let quoted = price_row(Some(1234.5), Some(-2.5), Currency::USD, GemCurrencyStyle::Short);
        let GemPriceRow { price, change } = quoted;
        let price = price.expect("a quoted price is shown");
        let change = change.expect("a change is shown beside it");

        assert_eq!(price.value, 1234.5);
        assert_eq!(price.unit, crate::formatted_number::GemNumberUnit::Currency { code: "USD".to_string() });
        assert_eq!(change.tone, crate::formatted_number::GemValueTone::Negative, "a falling price reads red on both apps");

        let tiny = |style| price_row(Some(0.00000783), None, Currency::USD, style).price.expect("a tiny price is still quoted").display;
        assert_eq!(
            tiny(GemCurrencyStyle::Short),
            crate::formatted_number::GemNumberDisplay::BelowThreshold { threshold: 0.0001, places: 4 },
            "a list row reads <$0.0001 instead of wrapping"
        );
        assert_eq!(
            tiny(GemCurrencyStyle::Currency),
            crate::formatted_number::GemNumberDisplay::Number {
                precision: crate::precision::GemPrecision::Fraction { min: 2, max: 9 }
            },
            "a detail row has the width for the digits"
        );

        let unquoted = price_row(Some(0.0), None, Currency::USD, GemCurrencyStyle::Short);
        assert_eq!(unquoted, GemPriceRow { price: None, change: None }, "neither app has to decide what a zero price reads as");
        assert_eq!(price_row(None, None, Currency::USD, GemCurrencyStyle::Short), GemPriceRow { price: None, change: None });
        assert_eq!(price_row(Some(-10.0), None, Currency::USD, GemCurrencyStyle::Short).price, None, "a price below zero is no price");
    }

    #[test]
    fn test_the_earn_row_reads_its_apr_the_same_way_stake_does() {
        let earn_enabled = AssetMetaData {
            is_earn_enabled: true,
            earn_apr: Some(4.0),
            ..AssetMetaData::mock()
        };
        let rows = sections(&Asset::from_chain(Chain::Ethereum), &earn_enabled, &GemAssetBalance::mock(), Some(1.0), Some(&[]));
        let earn = rows.iter().flat_map(|section| section.rows.clone()).find_map(|row| match row {
            GemAssetDetailRow::Row { row, action } if matches!(row, GemListRow::Amount { title: GemListRowTitle::StakeApr, .. } | GemListRow::Text { title: GemListRowTitle::StakeApr, .. }) => {
                assert_eq!(action, Some(GemRowAction::Earn), "the rate opens earn");
                Some(row)
            }
            _ => None,
        });

        assert_eq!(earn, EARN_OFFERED.then(|| crate::services::stake::rules::earn_apr_row(&[], Some(4.0))));
    }

    #[test]
    fn test_details_sections_list_price_network_and_balances_in_order() {
        let token = Asset::mock_ethereum_usdc();
        let reserving = GemAssetBalance {
            reserved: GemBigUint::from(10u32),
            ..GemAssetBalance::mock_with_available(100)
        };
        let sections = sections(&token, &AssetMetaData::mock(), &reserving, Some(1.0), Some(&[]));

        assert_eq!(sections.iter().map(|section| section.title).collect::<Vec<_>>(), vec![GemListSectionTitle::None, GemListSectionTitle::Balances]);
        assert!(matches!(
            sections[0].rows[0],
            GemAssetDetailRow::Row {
                row: GemListRow::Quote { title: GemListRowTitle::Price, .. },
                action: Some(GemRowAction::Price),
            }
        ));
        assert_eq!(
            sections[0].rows[1],
            GemAssetDetailRow::Row {
                row: GemListRow::Network {
                    title: GemListRowTitle::Network,
                    chain: Chain::Ethereum,
                    name: "Ethereum (ERC20)".to_string(),
                },
                action: Some(GemRowAction::Network),
            }
        );
        assert!(sections[1].rows.iter().all(|row| matches!(row, GemAssetDetailRow::Balance { .. })));
    }

    #[test]
    fn test_details_sections_open_no_stake_behind_an_activation_or_multi_signature_banner() {
        let tron = Asset::from_chain(Chain::Tron);
        let stakeable = AssetMetaData {
            is_stake_enabled: true,
            ..AssetMetaData::mock()
        };
        let stake_action = |banner_events: &[BannerEvent]| {
            details_sections(DetailsSectionsInput {
                wallet_type: WalletType::Multicoin,
                asset: &tron,
                metadata: &stakeable,
                balance: &GemAssetBalance::mock_with_available(100),
                price: Some(1.0),
                price_change_percentage_24h: None,
                currency: Currency::USD,
                price_alerts: Some(&[]),
                fee_balance_metadata: None,
                banner_events,
                related_asset: None,
            })
            .into_iter()
            .flat_map(|section| section.rows)
            .find_map(|row| match row {
                GemAssetDetailRow::Balance { row, action } if matches!(row.row, GemBalanceRow::Staked { .. }) => Some(action),
                _ => None,
            })
            .expect("a stakeable asset lists its stake balance")
        };

        for event in [BannerEvent::ActivateAsset, BannerEvent::AccountBlockedMultiSignature] {
            assert_eq!(stake_action(&[BannerEvent::Stake, event]), None, "{event:?} locks the stake row like the header");
        }
        assert_eq!(stake_action(&[BannerEvent::Stake]), Some(GemRowAction::Stake));
        assert_eq!(
            balance_action(
                &GemBalanceRow::Reserved {
                    value: GemBigUint::ZERO,
                    url: Some("https://explorer/reserve".to_string())
                },
                false
            ),
            Some(GemRowAction::Explorer { url: "https://explorer/reserve".to_string() }),
            "the reserve page is information, not an action on the account"
        );
    }

    #[test]
    fn test_a_balance_row_opens_stake_earn_or_the_reserve_on_the_explorer() {
        let staked = GemBalanceRow::Staked { value: GemBigUint::ZERO };
        let reserved = |url: Option<&str>| GemBalanceRow::Reserved {
            value: GemBigUint::ZERO,
            url: url.map(str::to_string),
        };

        assert_eq!(balance_action(&staked, true), Some(GemRowAction::Stake));
        assert_eq!(balance_action(&GemBalanceRow::Earn { value: GemBigUint::ZERO }, true), Some(GemRowAction::Earn));
        assert_eq!(balance_action(&reserved(Some("https://explorer/reserve")), true), Some(GemRowAction::Explorer { url: "https://explorer/reserve".to_string() }));
        assert_eq!(balance_action(&reserved(None), true), None, "a reserve without a page is not tappable");
        assert_eq!(balance_action(&GemBalanceRow::Available { value: GemBigUint::ZERO }, true), None);
    }

    #[test]
    fn test_the_header_fiat_value_counts_the_whole_balance_and_hides_without_value() {
        let usdc = Asset::mock_ethereum_usdc();
        let balance = GemAssetBalance {
            staked: GemBigUint::from(500_000u32),
            reserved: GemBigUint::from(9_000_000u32),
            ..GemAssetBalance::mock_with_available(1_000_000)
        };

        assert_eq!(fiat_value(&usdc, &balance, Some(2.0), Currency::EUR), Some(GemFormattedNumber::currency(3.0, Currency::EUR, GemCurrencyStyle::Currency)));
        assert_eq!(fiat_value(&usdc, &balance, None, Currency::USD), None);
        assert_eq!(fiat_value(&usdc, &balance, Some(0.0), Currency::USD), None);
        assert_eq!(fiat_value(&usdc, &GemAssetBalance::mock(), Some(2.0), Currency::USD), None);
    }

    #[test]
    fn test_a_native_asset_is_titled_by_its_chain() {
        let mut stale = Asset::from_chain(Chain::Ethereum);
        stale.name = "Ether (old)".to_string();
        assert_eq!(asset_title(&stale), "Ethereum", "a native row reads the chain's own name, not the stored one");

        let token = Asset::mock_ethereum_usdc();
        assert_eq!(asset_title(&token), token.name, "a token keeps the name it was stored with");
    }

    #[test]
    fn test_details_sections_count_displayed_price_alerts_only_with_a_price() {
        let asset = Asset::from_chain(Chain::Ethereum);
        let metadata = AssetMetaData::mock();
        let balance = GemAssetBalance::mock();
        let auto = PriceAlert::new_auto(AssetId::from_chain(Chain::Ethereum), Currency::USD);
        let manual = PriceAlert::new_price(AssetId::from_chain(Chain::Ethereum), Currency::USD, 120.0, PriceAlertDirection::Up);
        let mut notified = PriceAlert::new_price(AssetId::from_chain(Chain::Ethereum), Currency::USD, 140.0, PriceAlertDirection::Up);
        notified.last_notified_at = Some(DateTime::now());
        let alerts_row = |price: Option<f64>, alerts: Option<Vec<PriceAlert>>| {
            sections(&asset, &metadata, &balance, price, alerts.as_deref())[0].rows.iter().find_map(|row| match row {
                GemAssetDetailRow::Row {
                    row: GemListRow::Link {
                        title: GemListRowTitle::PriceAlerts, value, ..
                    },
                    ..
                } => value.clone(),
                _ => None,
            })
        };

        assert_eq!(alerts_row(Some(1.0), Some(vec![auto.clone(), manual, notified.clone()])), Some("2".to_string()));
        assert_eq!(alerts_row(Some(1.0), None), None, "no alert row where the app cannot push");
        assert_eq!(alerts_row(Some(1.0), Some(vec![notified])), None);
        assert_eq!(alerts_row(Some(0.0), Some(vec![auto.clone()])), None);
        assert_eq!(alerts_row(None, Some(vec![auto])), None);
        assert_eq!(alerts_row(Some(1.0), Some(vec![])), None);
    }

    #[test]
    fn test_asset_options_offer_the_explorer_links_that_exist_then_share() {
        let link = |name: &str| BlockExplorerLink {
            name: name.to_string(),
            link: format!("https://{name}"),
        };

        assert_eq!(
            asset_options(Some(link("address")), Some(link("token"))),
            vec![GemAssetOption::ViewAddress { link: link("address") }, GemAssetOption::ViewToken { link: link("token") }, GemAssetOption::Share]
        );
        assert_eq!(asset_options(None, None), vec![GemAssetOption::Share], "a coin without an address still shares");
    }

    #[test]
    fn test_details_state_reports_the_auto_alert() {
        let plain = AssetMetaData::mock();
        let auto = PriceAlert::new_auto(AssetId::from_chain(Chain::Ethereum), Currency::USD);
        let manual = PriceAlert::new_price(AssetId::from_chain(Chain::Ethereum), Currency::USD, 120.0, PriceAlertDirection::Up);
        let mut notified = PriceAlert::new_price(AssetId::from_chain(Chain::Ethereum), Currency::USD, 140.0, PriceAlertDirection::Up);
        notified.last_notified_at = Some(DateTime::now());
        let state = |alerts: Option<Vec<PriceAlert>>| details_state(WalletType::Multicoin, &plain, &[], alerts.as_deref());

        assert_eq!(state(Some(vec![auto, manual.clone(), notified])).price_alert, Some(GemPriceAlertToggle::Enabled));
        assert_eq!(state(Some(vec![manual])).price_alert, Some(GemPriceAlertToggle::Disabled));
        assert_eq!(state(None).price_alert, None, "no toggle where the app cannot push");
    }

    #[test]
    fn test_every_select_flow_names_its_own_screen() {
        assert_eq!(select_asset_flow(GemSelectAssetType::Manage, None).title, GemSelectAssetTitle::ManageTokenList);
        assert_eq!(select_asset_flow(GemSelectAssetType::SwapPay, None).title, GemSelectAssetTitle::SwapPay);
        assert_eq!(select_asset_flow(GemSelectAssetType::SwapReceive { pay_asset_id: None }, None).title, GemSelectAssetTitle::SwapReceive);
        assert_eq!(select_asset_flow(GemSelectAssetType::PriceAlert, None).title, GemSelectAssetTitle::SelectAsset);
        assert_eq!(
            select_asset_flow(GemSelectAssetType::ReceiveCollection, None).assets_section,
            GemSelectAssetSection::Networks,
            "a collection is received on a network, not on an asset"
        );
        assert_eq!(select_asset_flow(GemSelectAssetType::Receive, None).assets_section, GemSelectAssetSection::Assets);
    }

    #[test]
    fn test_recents_show_only_outside_a_search_and_when_there_are_some() {
        let flow = select_asset_flow(GemSelectAssetType::Send, None);

        assert!(flow.shows_recents(false, true));
        assert!(!flow.shows_recents(true, true));
        assert!(!flow.shows_recents(false, false));
    }

    #[test]
    fn test_add_token_and_the_chain_filter_need_chains_to_act_on() {
        let flow = select_asset_flow(GemSelectAssetType::Send, None);
        let manage = select_asset_flow(GemSelectAssetType::Manage, None);

        assert!(manage.add_custom_token && manage.shows_add_token(true, true));
        assert!(!manage.shows_add_token(false, true), "a wallet that holds no tokens cannot add one");
        assert!(!manage.shows_add_token(true, false), "there is nothing to add a token to without a chain");
        assert!(flow.shows_chain_filter(true, true));
        assert!(!manage.shows_chain_filter(false, true), "a single chain wallet has nothing to filter");
        assert!(!manage.shows_chain_filter(true, false));
    }

    #[test]
    fn test_details_sections_offer_earn_until_there_is_an_earn_balance() {
        let asset = Asset::from_chain(Chain::Ethereum);
        let earn_enabled = AssetMetaData {
            is_earn_enabled: true,
            earn_apr: Some(4.0),
            ..AssetMetaData::mock()
        };
        let earning = GemAssetBalance {
            earn: GemBigUint::from(100u32),
            ..GemAssetBalance::mock()
        };
        let offers_earn = |metadata: &AssetMetaData, balance: &GemAssetBalance| {
            sections(&asset, metadata, balance, Some(1.0), Some(&[])).iter().flat_map(|section| section.rows.clone()).any(|row| {
                matches!(
                    row,
                    GemAssetDetailRow::Row {
                        row: GemListRow::Amount { title: GemListRowTitle::StakeApr, .. } | GemListRow::Text { title: GemListRowTitle::StakeApr, .. },
                        ..
                    }
                )
            })
        };

        assert_eq!(offers_earn(&earn_enabled, &GemAssetBalance::mock()), EARN_OFFERED);
        assert!(!offers_earn(&earn_enabled, &earning));
        assert!(!offers_earn(&AssetMetaData::mock(), &GemAssetBalance::mock()));
    }

    #[test]
    fn test_details_state_empty_transactions_prefer_buy_then_swap() {
        let swappable = AssetMetaData {
            is_swap_enabled: true,
            ..AssetMetaData::mock()
        };
        let tradable = AssetMetaData { is_buy_enabled: true, ..swappable };
        let actions = |wallet_type, metadata: &AssetMetaData| state(wallet_type, metadata, &[]).empty_state.actions;
        assert_eq!(actions(WalletType::Multicoin, &tradable), vec![GemEmptyStateAction::Buy]);
        assert_eq!(actions(WalletType::Multicoin, &swappable), vec![GemEmptyStateAction::Swap]);
        assert_eq!(actions(WalletType::Multicoin, &AssetMetaData::mock()), vec![]);
        assert_eq!(actions(WalletType::View, &tradable), vec![], "a watch-only wallet is offered nothing");
    }
}
