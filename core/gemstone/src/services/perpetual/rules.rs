use crate::percentage::GemPercentageStyle;
use crate::precision::GemCurrencyStyle;
use number_formatter::{BigNumberFormatter, NumberFormatterError};
use primitives::chart::{ChartCandleStick, ChartCandleUpdate};
use primitives::currency::Currency;
use primitives::known_assets::HYPERCORE_PERPETUAL_USDC;
use primitives::perpetual::{PerpetualBalance, PerpetualData, PerpetualMarketData, PerpetualPrice};
use primitives::{
    Account, Asset, AssetBasic, AssetId, AssetPrice, AssetProperties, AssetScore, AssetType, Chain, ChartPeriod, Perpetual, PerpetualAccountMode, PerpetualDirection, PerpetualMarginType, PerpetualPosition, PerpetualProvider, WalletType,
};
use primitives::{DateTime, PriceChangeCalculator};
use strum::IntoEnumIterator;

use super::model::{
    GemCandleTooltip, GemCandleTooltipCell, GemCandleTooltipRow, GemMarketsRefreshTrigger, GemPerpetualAssociatedAssetRow, GemPerpetualButton, GemPerpetualButtonRow, GemPerpetualChartLayout, GemPerpetualChartLine,
    GemPerpetualChartLineKind, GemPerpetualCloseInput, GemPerpetualConfirmDetails, GemPerpetualConfirmDetailsSummary, GemPerpetualDepositTarget, GemPerpetualDetails, GemPerpetualMarketCounts, GemPerpetualMarketQuery,
    GemPerpetualMarketSection, GemPerpetualMarketView, GemPerpetualOrderAction, GemPerpetualOrderInput, GemPerpetualPositionAction, GemPerpetualPositionDetail, GemPerpetualPositionDetailRow, GemPerpetualPositionKind,
    GemPerpetualPositionRow, GemPerpetualSection, GemPerpetualTransferData, PerpetualMarketLine, PerpetualOpenLine, PerpetualPositionLine,
};
use crate::formatted_number::{GemFormattedNumber, GemValueTone, value_tone};
use crate::models::custom_types::GemBigInt;
use crate::models::list::{GemGroup, GemInfoTopic, GemListRow, GemListRowTitle};
use crate::models::placeholder::EMPTY_VALUE;
use crate::models::state::GemListPhase;
use crate::perpetual::GemPerpetual;
use crate::services::assets::model::{GemHeaderActions, GemHeaderButton, GemHeaderButtonAction, GemPriceRow, GemRowText, GemValueHeader};
use crate::services::clock::is_outdated;
use crate::services::empty_state::{GemEmptyStateKind, empty_state};
use crate::services::error::GemServiceError;
use crate::services::localization::{GemLocalizedText, GemPositionChange, GemTriggerOrder};
use crate::services::transfer::GemTransferData;
use num_bigint::BigUint;
use primitives::{PerpetualClosingPosition, PerpetualConfirmData, PerpetualModifyConfirmData, PerpetualModifyPositionType, PerpetualReduceData, PerpetualType};
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::config::perpetual_config::leverage_options;
use crate::models::asset::wallet_default_assets;
use crate::services::amount::model::GemLeverageSelection;
use crate::services::balance::{GemBalanceUpdate, GemBalanceUpdateType};
use crate::services::settings::rules::leverage_option;

pub use gem_hypercore::provider::perpetual::candle_interval;

const MARKETS_REFRESH_INTERVAL_SECONDS: u32 = 60 * 60;

const DEFAULT_SLIPPAGE_PERCENT: f64 = 2.0;
const HOURS_PER_YEAR: f64 = 24.0 * 365.0;

const CHART_RANGE_PADDING_FRACTION: f64 = 0.05;
const CHART_RANGE_FLOOR_FRACTION: f64 = 0.95;
const CHART_LINE_VISIBILITY_BUFFER_FRACTION: f64 = 0.5;
const CHART_LABEL_OVERLAP_FRACTION: f64 = 0.06;
const CHART_CURRENT_PRICE_CLEARANCE_FRACTION: f64 = 0.08;
const CHART_MINIMUM_SPAN_FRACTION: f64 = 0.001;
const CHART_MINIMUM_SPAN: f64 = 1e-9;
const CHART_LEVEL_COUNT: usize = 4;

pub fn perpetual_asset_basics(data: &[PerpetualData]) -> Vec<AssetBasic> {
    data.iter()
        .map(|item| {
            AssetBasic::new(
                item.asset.clone(),
                AssetProperties {
                    is_enabled: false,
                    is_buyable: false,
                    is_sellable: false,
                    is_swapable: false,
                    is_stakeable: false,
                    staking_apr: None,
                    is_earnable: false,
                    earn_apr: None,
                    has_image: false,
                    has_candles: false,
                    has_price: false,
                },
                AssetScore::new(0),
            )
        })
        .collect()
}

pub fn confirm_details(asset: &Asset, perpetual_type: &PerpetualType) -> Option<GemPerpetualConfirmDetails> {
    let (direction, data, summarised_by) = match perpetual_type {
        PerpetualType::Open { data } => (data.direction.clone(), data, SummarisedBy::Position),
        PerpetualType::Close { data } => (data.direction.clone(), data, SummarisedBy::Pnl),
        PerpetualType::Increase { data } => (data.direction.clone(), data, SummarisedBy::Change(GemPositionChange::Increase)),
        PerpetualType::Reduce { data } => (data.position_direction.clone(), &data.data, SummarisedBy::Change(GemPositionChange::Reduce)),
        PerpetualType::Modify { .. } => return None,
    };
    let pnl = data.closing.as_ref().map(|closing| pnl_text(closing.pnl, closing.initial_margin));
    let summary = match summarised_by {
        SummarisedBy::Position => GemPerpetualConfirmDetailsSummary {
            text: Some(position_text(&direction, data.leverage)),
            tone: direction_tone(&direction),
        },
        SummarisedBy::Pnl => GemPerpetualConfirmDetailsSummary {
            text: pnl.as_ref().map(|(text, _)| text.clone()),
            tone: pnl.as_ref().map_or(GemValueTone::Neutral, |(_, tone)| *tone),
        },
        SummarisedBy::Change(change) => GemPerpetualConfirmDetailsSummary {
            text: Some(GemLocalizedText::PositionChange { change, direction: direction.clone() }),
            tone: GemValueTone::Neutral,
        },
    };
    Some(GemPerpetualConfirmDetails {
        id: data.base_asset.id.to_string(),
        summary,
        sections: details_sections(asset, &direction, data, pnl),
    })
}

enum SummarisedBy {
    Position,
    Pnl,
    Change(GemPositionChange),
}

fn details_sections(asset: &Asset, direction: &PerpetualDirection, data: &PerpetualConfirmData, pnl: Option<(GemLocalizedText, GemValueTone)>) -> Vec<GemGroup> {
    let label = |title: GemListRowTitle, text: GemLocalizedText, tone: GemValueTone| GemListRow::Label {
        title,
        text,
        tone,
        info: None,
        progress: false,
    };
    let amount = |title: GemListRowTitle, amount: GemFormattedNumber| GemListRow::Amount { title, amount, info: None };

    let mut position_rows = vec![label(GemListRowTitle::Position, position_text(direction, data.leverage), direction_tone(direction))];
    if let Some((text, tone)) = pnl {
        position_rows.push(label(GemListRowTitle::Pnl, text, tone));
    }

    let mut price_rows = vec![amount(GemListRowTitle::MarketPrice, display_price(asset, data.market_price))];
    if let Some(closing) = &data.closing {
        price_rows.push(amount(GemListRowTitle::EntryPrice, display_price(asset, closing.entry_price)));
    }
    price_rows.push(amount(GemListRowTitle::Slippage, GemFormattedNumber::percentage(data.slippage, GemPercentageStyle::Unsigned)));

    [
        Some(position_rows),
        Some(vec![
            amount(GemListRowTitle::Margin, GemFormattedNumber::usd(data.margin_amount)),
            amount(GemListRowTitle::Size, GemFormattedNumber::usd(data.fiat_value)),
        ]),
        trigger_order_section(asset, data),
        Some(price_rows),
    ]
    .into_iter()
    .flatten()
    .map(GemGroup::untitled)
    .collect()
}

fn trigger_order_lines(asset: &Asset, take_profit: TriggerOrderState, stop_loss: TriggerOrderState) -> Vec<GemLocalizedText> {
    let line = |order: GemTriggerOrder, state: TriggerOrderState| {
        (state.price.is_some() || state.is_cleared).then(|| GemLocalizedText::TriggerOrder {
            order,
            price: state.price.map(|price| display_price(asset, price)),
        })
    };
    [line(GemTriggerOrder::TakeProfit, take_profit), line(GemTriggerOrder::StopLoss, stop_loss)].into_iter().flatten().collect()
}

#[derive(Debug, Clone, Copy, Default)]
struct TriggerOrderState {
    price: Option<f64>,
    is_cleared: bool,
}

impl TriggerOrderState {
    fn set(price: Option<f64>) -> Self {
        Self { price, is_cleared: false }
    }
}

pub fn amount_autoclose_row(asset: &Asset, take_profit: Option<f64>, stop_loss: Option<f64>) -> GemListRow {
    let lines = trigger_order_lines(asset, TriggerOrderState::set(take_profit), TriggerOrderState::set(stop_loss));
    GemListRow::Lines {
        title: GemListRowTitle::AutoClose,
        lines: match lines.is_empty() {
            true => vec![GemLocalizedText::Text { text: EMPTY_VALUE.to_string() }],
            false => lines,
        },
        info: Some(GemInfoTopic::AutoClose),
    }
}

fn trigger_order_section(asset: &Asset, data: &PerpetualConfirmData) -> Option<Vec<GemListRow>> {
    let price = |value: &Option<String>| TriggerOrderState::set(value.as_ref().and_then(|value| value.parse::<f64>().ok()));
    let lines = trigger_order_lines(asset, price(&data.take_profit), price(&data.stop_loss));
    (!lines.is_empty()).then_some(vec![GemListRow::Lines {
        title: GemListRowTitle::AutoClose,
        lines,
        info: None,
    }])
}

fn position_text(direction: &PerpetualDirection, leverage: u8) -> GemLocalizedText {
    GemLocalizedText::Position {
        direction: direction.clone(),
        leverage: GemFormattedNumber::leverage(leverage as f64),
    }
}

fn direction_tone(direction: &PerpetualDirection) -> GemValueTone {
    match direction {
        PerpetualDirection::Long => GemValueTone::Positive,
        PerpetualDirection::Short => GemValueTone::Negative,
    }
}

fn pnl_text(pnl: f64, initial_margin: f64) -> (GemLocalizedText, GemValueTone) {
    let amount = GemFormattedNumber::signed_usd(pnl);
    let tone = amount.tone;
    (
        GemLocalizedText::Pnl {
            amount,
            percent: GemFormattedNumber::percentage(PriceChangeCalculator::pnl_percentage(pnl, initial_margin), GemPercentageStyle::Signed),
        },
        tone,
    )
}

fn initial_margin(entry_price: f64, size: f64, leverage: u8) -> f64 {
    entry_price * size / f64::from(leverage)
}

pub fn modify_row(asset: &Asset, data: &PerpetualModifyConfirmData) -> Option<GemListRow> {
    leverage_row(data).or_else(|| autoclose_row(asset, data))
}

fn leverage_row(data: &PerpetualModifyConfirmData) -> Option<GemListRow> {
    data.modify_types.iter().find_map(|modify| match modify {
        PerpetualModifyPositionType::Leverage { leverage, .. } => Some(GemListRow::Amount {
            title: GemListRowTitle::Leverage,
            amount: GemFormattedNumber::leverage(f64::from(*leverage)),
            info: None,
        }),
        PerpetualModifyPositionType::Tpsl { .. } | PerpetualModifyPositionType::Cancel { .. } => None,
    })
}

fn autoclose_row(asset: &Asset, data: &PerpetualModifyConfirmData) -> Option<GemListRow> {
    let orders = data.modify_types.iter().find_map(|modify| match modify {
        PerpetualModifyPositionType::Tpsl { order } => Some(order),
        PerpetualModifyPositionType::Cancel { .. } | PerpetualModifyPositionType::Leverage { .. } => None,
    });
    let canceled: HashSet<u64> = data
        .modify_types
        .iter()
        .filter_map(|modify| match modify {
            PerpetualModifyPositionType::Cancel { orders } => Some(orders),
            PerpetualModifyPositionType::Tpsl { .. } | PerpetualModifyPositionType::Leverage { .. } => None,
        })
        .flatten()
        .map(|order| order.order_id)
        .collect();

    let take_profit = orders.and_then(|orders| orders.take_profit.as_ref()).and_then(|value| value.parse::<f64>().ok());
    let stop_loss = orders.and_then(|orders| orders.stop_loss.as_ref()).and_then(|value| value.parse::<f64>().ok());
    let take_profit_cleared = take_profit.is_none() && data.take_profit_order_id.is_some_and(|id| canceled.contains(&id));
    let stop_loss_cleared = stop_loss.is_none() && data.stop_loss_order_id.is_some_and(|id| canceled.contains(&id));

    let lines = trigger_order_lines(
        asset,
        TriggerOrderState {
            price: take_profit,
            is_cleared: take_profit_cleared,
        },
        TriggerOrderState {
            price: stop_loss,
            is_cleared: stop_loss_cleared,
        },
    );
    (!lines.is_empty()).then_some(GemListRow::Lines {
        title: GemListRowTitle::AutoClose,
        lines,
        info: None,
    })
}

pub fn chart_layout(candles: &[ChartCandleStick], current: &ChartCandleStick, position: Option<&PerpetualPosition>, price_decimals: usize) -> GemPerpetualChartLayout {
    let candle_low = candles.iter().map(|candle| candle.low).reduce(f64::min).unwrap_or(0.0);
    let candle_high = candles.iter().map(|candle| candle.high).reduce(f64::max).unwrap_or(1.0);
    let buffer = (candle_high - candle_low) * CHART_LINE_VISIBILITY_BUFFER_FRACTION;
    let mut lines: Vec<(GemPerpetualChartLineKind, f64)> = position
        .map(chart_lines)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, price)| *price >= candle_low - buffer && *price <= candle_high + buffer)
        .collect();
    lines.sort_by(|a, b| a.1.total_cmp(&b.1));
    let lowest = lines.first().map_or(candle_low, |(_, price)| price.min(candle_low));
    let highest = lines.last().map_or(candle_high, |(_, price)| price.max(candle_high));
    let span = (highest - lowest).max(highest.abs() * CHART_MINIMUM_SPAN_FRACTION + CHART_MINIMUM_SPAN);
    let padding = span * CHART_RANGE_PADDING_FRACTION;
    let price_low = if lowest > 0.0 { (lowest - padding).max(lowest * CHART_RANGE_FLOOR_FRACTION) } else { lowest - padding };
    let price_high = highest + padding;
    let overlap_threshold = (price_high - price_low) * CHART_LABEL_OVERLAP_FRACTION;
    let mut previous: Option<(f64, usize)> = None;
    let lines = lines
        .into_iter()
        .map(|(kind, price)| {
            let overlap_level = match previous {
                Some((last, level)) if price - last < overlap_threshold => level + 1,
                _ => 0,
            };
            previous = Some((price, overlap_level));
            let price = GemFormattedNumber::plain(price, price_decimals);
            GemPerpetualChartLine {
                kind,
                label: GemLocalizedText::ChartLine { kind, price: price.clone() },
                price,
                overlap_level,
            }
        })
        .collect();
    GemPerpetualChartLayout {
        price_low,
        price_high,
        levels: chart_levels(price_low, price_high, current.close, price_decimals),
        lines,
        current_price: GemFormattedNumber::plain(current.close, price_decimals),
        current_tone: value_tone(current.close - current.open),
        tones: candles.iter().map(|candle| value_tone(candle.close - candle.open)).collect(),
        volume_high: candles.iter().map(|candle| candle.volume).fold(0.0, f64::max),
    }
}

fn chart_levels(price_low: f64, price_high: f64, current_price: f64, price_decimals: usize) -> Vec<GemFormattedNumber> {
    let span = price_high - price_low;
    let padding = span * CHART_RANGE_PADDING_FRACTION / (1.0 + 2.0 * CHART_RANGE_PADDING_FRACTION);
    let clearance = span * CHART_CURRENT_PRICE_CLEARANCE_FRACTION;
    (0..CHART_LEVEL_COUNT)
        .map(|index| price_low + padding + (span - 2.0 * padding) * index as f64 / (CHART_LEVEL_COUNT - 1) as f64)
        .filter(|level| (level - current_price).abs() >= clearance)
        .map(|level| GemFormattedNumber::plain(level, price_decimals))
        .collect()
}

fn chart_lines(position: &PerpetualPosition) -> Vec<(GemPerpetualChartLineKind, f64)> {
    [
        (GemPerpetualChartLineKind::Entry, Some(position.entry_price)),
        (GemPerpetualChartLineKind::TakeProfit, position.take_profit.as_ref().map(|order| order.price)),
        (GemPerpetualChartLineKind::StopLoss, position.stop_loss.as_ref().map(|order| order.price)),
        (GemPerpetualChartLineKind::Liquidation, position.liquidation_price.filter(|price| *price > 0.0)),
    ]
    .into_iter()
    .filter_map(|(kind, price)| price.map(|price| (kind, price)))
    .collect()
}

pub fn funding_apr(funding: f64) -> f64 {
    funding * HOURS_PER_YEAR
}

pub fn slippage_percent(slippage: Option<f64>) -> f64 {
    slippage.unwrap_or(DEFAULT_SLIPPAGE_PERCENT)
}

impl GemPerpetualOrderAction {
    fn opens_position(&self) -> bool {
        match self {
            Self::Open | Self::Increase => true,
            Self::Reduce { .. } => false,
        }
    }
}

fn slippage_price(market_price: f64, direction: PerpetualDirection, opens: bool, slippage: f64) -> f64 {
    let fraction = slippage / 100.0;
    let multiplier = match (direction, opens) {
        (PerpetualDirection::Long, true) | (PerpetualDirection::Short, false) => 1.0 + fraction,
        (PerpetualDirection::Long, false) | (PerpetualDirection::Short, true) => 1.0 - fraction,
    };
    market_price * multiplier
}

fn order_amounts(usd_amount: f64, leverage: u8, price: f64) -> (f64, f64, f64) {
    let size = (usd_amount * f64::from(leverage)) / price;
    let fiat_value = price * size;
    let margin_amount = fiat_value / f64::from(leverage);
    (size, fiat_value, margin_amount)
}

fn reduce_amounts(usd_amount: f64, position: &PerpetualPosition, price: f64) -> (f64, f64, f64) {
    let size = position.size * usd_amount / position.margin_amount;
    (size, price * size, usd_amount)
}

pub fn spot_is_perpetual_collateral(mode: PerpetualAccountMode) -> bool {
    match mode {
        PerpetualAccountMode::Standard => false,
        PerpetualAccountMode::Unified => true,
    }
}

pub fn show_perpetuals(enabled: bool, wallet_type: WalletType, chains: &[Chain]) -> bool {
    enabled && supports_perpetuals(wallet_type, chains)
}

pub fn supports_perpetuals(wallet_type: WalletType, chains: &[Chain]) -> bool {
    wallet_type == WalletType::Multicoin && chains.iter().copied().any(is_hyperliquid_chain)
}

fn is_hyperliquid_chain(chain: Chain) -> bool {
    matches!(chain, Chain::Arbitrum | Chain::HyperCore | Chain::Hyperliquid)
}

pub fn perpetual_address(accounts: &[Account]) -> Option<String> {
    accounts.iter().find(|account| is_hyperliquid_chain(account.chain)).map(|account| account.address.clone())
}

impl GemMarketsRefreshTrigger {
    pub(super) fn should_sync_markets(self, updated_at: Option<i64>, now: i64) -> bool {
        match self {
            Self::UserRequested => true,
            Self::Scheduled => is_outdated(updated_at, now, MARKETS_REFRESH_INTERVAL_SECONDS),
        }
    }
}

pub fn balance_update(balance: &PerpetualBalance) -> Result<GemBalanceUpdate, NumberFormatterError> {
    let asset = &*HYPERCORE_PERPETUAL_USDC;
    let value = |amount: f64| BigNumberFormatter::value_from_amount_biguint(amount, asset.decimals);
    Ok(GemBalanceUpdate {
        asset_id: asset.id.clone(),
        update_type: GemBalanceUpdateType::Perpetual {
            available: value(balance.available)?,
            reserved: value(balance.reserved)?,
            withdrawable: value(balance.withdrawable)?,
        },
    })
}

pub fn display_price(asset: &Asset, price: f64) -> GemFormattedNumber {
    match asset.chain().perpetual_provider() {
        Some(provider) => GemPerpetual::new(provider).display_price(price, asset.decimals),
        None => GemFormattedNumber::usd(price),
    }
}

pub fn collateral_asset_id(chain: Chain) -> Option<AssetId> {
    wallet_default_assets(chain).into_iter().find(|asset| asset.asset_type == AssetType::PERPETUAL).map(|asset| asset.id)
}

pub fn balance_total(balance: Option<&PerpetualBalance>) -> GemFormattedNumber {
    GemFormattedNumber::usd(balance.map_or(0.0, |balance| balance.available + balance.reserved))
}

pub fn deposit_target(assets: Vec<Asset>, funded: &[AssetId]) -> GemPerpetualDepositTarget {
    let funded_assets: Vec<Asset> = assets.iter().filter(|asset| funded.contains(&asset.id)).cloned().collect();
    match (funded_assets.as_slice(), assets.first()) {
        ([asset], _) | ([], Some(asset)) => GemPerpetualDepositTarget::Amount { asset: asset.clone() },
        _ => GemPerpetualDepositTarget::SelectAsset,
    }
}

pub fn balance_header(balance: Option<PerpetualBalance>, wallet_type: WalletType, allows_actions: bool) -> GemValueHeader {
    let (available, withdrawable) = balance.as_ref().map_or((0.0, 0.0), |balance| (balance.available, balance.withdrawable));
    let actions = match wallet_type {
        WalletType::View => GemHeaderActions::WatchOnly,
        WalletType::Multicoin | WalletType::Single | WalletType::PrivateKey => GemHeaderActions::Buttons {
            buttons: vec![
                GemHeaderButton::new(GemHeaderButtonAction::Withdraw { asset: HYPERCORE_PERPETUAL_USDC.clone() }, allows_actions && withdrawable > 0.0),
                GemHeaderButton::new(GemHeaderButtonAction::Deposit, allows_actions),
            ],
        },
    };
    GemValueHeader {
        icon: None,
        title: GemLocalizedText::Number { number: balance_total(balance.as_ref()) },
        subtitle: Some(GemRowText::neutral(GemLocalizedText::AvailableBalance { amount: GemFormattedNumber::usd(available) })),
        subtitle_icon: None,
        actions: Some(actions),
    }
}

pub fn collateral_asset_ids() -> Vec<AssetId> {
    PerpetualProvider::iter().filter_map(|provider| collateral_asset_id(provider_chain(&provider))).collect()
}

fn provider_chain(provider: &PerpetualProvider) -> Chain {
    match provider {
        PerpetualProvider::Hypercore => Chain::HyperCore,
    }
}

pub fn collateral_price(chain: Chain) -> Option<AssetPrice> {
    collateral_asset_id(chain).map(|asset_id| AssetPrice::new(asset_id, 1.0, 0.0, DateTime::now()))
}

pub fn order(provider: PerpetualProvider, input: GemPerpetualOrderInput) -> PerpetualType {
    let usd_amount = BigNumberFormatter::f64_value(&input.usdc_value, input.usdc_decimals);
    let slippage = slippage_percent(input.slippage);
    let (size, fiat_value, margin_amount) = match &input.action {
        GemPerpetualOrderAction::Open | GemPerpetualOrderAction::Increase => order_amounts(usd_amount, input.leverage, input.price),
        GemPerpetualOrderAction::Reduce { position } => reduce_amounts(usd_amount, position, input.price),
    };
    let price = slippage_price(input.price, input.direction.clone(), input.action.opens_position(), slippage);
    let formatter = GemPerpetual::new(provider);

    let data = PerpetualConfirmData {
        direction: input.direction,
        margin_type: input.margin_type,
        base_asset: input.base_asset,
        asset_index: input.asset_index,
        price: formatter.format_price(price, input.asset.decimals),
        fiat_value,
        size: formatter.format_size(size, input.asset.decimals),
        slippage,
        leverage: input.leverage,
        closing: None,
        market_price: input.price,
        margin_amount,
        take_profit: input.take_profit,
        stop_loss: input.stop_loss,
    };

    match input.action {
        GemPerpetualOrderAction::Open => PerpetualType::Open { data },
        GemPerpetualOrderAction::Increase => PerpetualType::Increase { data },
        GemPerpetualOrderAction::Reduce { position } => PerpetualType::Reduce {
            data: PerpetualReduceData {
                data,
                position_direction: position.direction,
            },
        },
    }
}

pub(super) fn asset_index(perpetual: &Perpetual) -> Result<i32, GemServiceError> {
    perpetual.identifier.parse().map_err(|_| GemServiceError::InvalidInput {
        msg: format!("perpetual {} has no asset index", perpetual.identifier),
    })
}

fn position_for(perpetual: &Perpetual, position: Option<PerpetualPosition>) -> Result<PerpetualPosition, GemServiceError> {
    position.ok_or_else(|| GemServiceError::InvalidInput {
        msg: format!("no position on {}", perpetual.identifier),
    })
}

pub(crate) fn margin_amount_value(position: &PerpetualPosition) -> BigUint {
    gem_hypercore::perpetual_formatter::usdc_value(position.margin_amount)
}

pub(crate) fn reduce_minimum_value(position: &PerpetualPosition, price: f64, size_decimals: u32) -> BigUint {
    BigUint::from(gem_hypercore::perpetual_formatter::PerpetualFormatter::minimum_reduce_usd_amount(price, size_decimals, position.size, position.margin_amount))
}

pub fn position_action(perpetual: &Perpetual, asset: &Asset, position: Option<PerpetualPosition>, kind: GemPerpetualPositionKind, margin_type: PerpetualMarginType) -> Result<GemPerpetualPositionAction, GemServiceError> {
    let asset_index = asset_index(perpetual)?;
    let data = |direction: PerpetualDirection, leverage: u8, margin_type: PerpetualMarginType| GemPerpetualTransferData {
        provider: perpetual.provider.clone(),
        direction,
        asset: asset.clone(),
        base_asset: HYPERCORE_PERPETUAL_USDC.clone(),
        asset_index,
        price: perpetual.price,
        leverage,
        margin_type,
    };
    Ok(match kind {
        GemPerpetualPositionKind::Open { direction } => {
            let margin_type = if perpetual.is_isolated_only { PerpetualMarginType::Isolated } else { margin_type };
            GemPerpetualPositionAction::Open {
                data: data(direction, perpetual.max_leverage, margin_type),
            }
        }
        GemPerpetualPositionKind::Increase => {
            let position = position_for(perpetual, position)?;
            GemPerpetualPositionAction::Increase {
                data: data(position.direction.clone(), position.leverage, position.margin_type),
            }
        }
        GemPerpetualPositionKind::Reduce => {
            let position = position_for(perpetual, position)?;
            GemPerpetualPositionAction::Reduce {
                data: data(position.direction.clone(), position.leverage, position.margin_type.clone()),
                position,
            }
        }
    })
}

pub fn close_transfer(perpetual: &Perpetual, asset: &Asset, position: Option<PerpetualPosition>) -> Result<GemTransferData, GemServiceError> {
    let position = position_for(perpetual, position)?;
    Ok(position_close_transfer(perpetual.provider.clone(), asset_index(perpetual)?, perpetual.price, asset.clone(), position))
}

pub fn leverage_selection(perpetual: &Perpetual, position: Option<PerpetualPosition>) -> Result<GemLeverageSelection, GemServiceError> {
    let position = position_for(perpetual, position)?;
    let options: BTreeSet<u8> = leverage_options(perpetual.max_leverage).into_iter().chain([position.leverage]).collect();
    Ok(GemLeverageSelection {
        options: options.into_iter().map(leverage_option).collect(),
        selected: leverage_option(position.leverage),
    })
}

pub fn leverage_transfer(perpetual: &Perpetual, asset: &Asset, position: Option<PerpetualPosition>, leverage: u8) -> Result<Option<GemTransferData>, GemServiceError> {
    let position = position_for(perpetual, position)?;
    if leverage == position.leverage {
        return Ok(None);
    }
    if !(1..=perpetual.max_leverage).contains(&leverage) {
        return Err(GemServiceError::InvalidInput {
            msg: format!("leverage {leverage}x is outside 1x to {}x on {}", perpetual.max_leverage, perpetual.identifier),
        });
    }
    let data = PerpetualModifyConfirmData {
        base_asset: HYPERCORE_PERPETUAL_USDC.clone(),
        asset_index: asset_index(perpetual)?,
        modify_types: vec![PerpetualModifyPositionType::Leverage { leverage, margin_type: position.margin_type }],
        take_profit_order_id: None,
        stop_loss_order_id: None,
    };
    Ok(Some(GemPerpetual::new(perpetual.provider.clone()).transfer_data(asset.clone(), PerpetualType::Modify { data }, GemBigInt::ZERO, false)))
}

fn position_close_transfer(provider: PerpetualProvider, asset_index: i32, market_price: f64, asset: Asset, position: PerpetualPosition) -> GemTransferData {
    let data = close_order(
        provider.clone(),
        GemPerpetualCloseInput {
            asset_index,
            direction: position.direction,
            margin_type: position.margin_type,
            base_asset: HYPERCORE_PERPETUAL_USDC.clone(),
            asset: asset.clone(),
            market_price,
            size: position.size,
            leverage: position.leverage,
            pnl: position.pnl,
            entry_price: position.entry_price,
            margin_amount: position.margin_amount,
            slippage: None,
        },
    );
    GemPerpetual::new(provider).transfer_data(asset, PerpetualType::Close { data }, GemBigInt::ZERO, false)
}

pub fn order_transfer(action: GemPerpetualPositionAction, usdc_value: GemBigInt, use_max_amount: bool, leverage: u8, take_profit: Option<f64>, stop_loss: Option<f64>) -> GemTransferData {
    let data = action.data().clone();
    let perpetual = GemPerpetual::new(data.provider.clone());
    let order_action = match &action {
        GemPerpetualPositionAction::Open { .. } => GemPerpetualOrderAction::Open,
        GemPerpetualPositionAction::Increase { .. } => GemPerpetualOrderAction::Increase,
        GemPerpetualPositionAction::Reduce { position, .. } if usdc_value > GemBigInt::ZERO && usdc_value == GemBigInt::from(margin_amount_value(position)) => {
            return position_close_transfer(data.provider, data.asset_index, data.price, data.asset, position.clone());
        }
        GemPerpetualPositionAction::Reduce { position, .. } => GemPerpetualOrderAction::Reduce { position: position.clone() },
    };
    let trigger = |price: Option<f64>| price.map(|price| perpetual.format_price(price, data.asset.decimals));
    let perpetual_type = order(
        data.provider.clone(),
        GemPerpetualOrderInput {
            action: order_action,
            direction: data.direction,
            margin_type: data.margin_type,
            base_asset: data.base_asset.clone(),
            asset: data.asset.clone(),
            asset_index: data.asset_index,
            price: data.price,
            usdc_value: usdc_value.clone(),
            usdc_decimals: data.base_asset.decimals,
            leverage,
            slippage: None,
            take_profit: trigger(take_profit),
            stop_loss: trigger(stop_loss),
        },
    );
    perpetual.transfer_data(data.asset, perpetual_type, usdc_value, use_max_amount)
}

pub fn close_order(provider: PerpetualProvider, input: GemPerpetualCloseInput) -> PerpetualConfirmData {
    let slippage = slippage_percent(input.slippage);
    let price = slippage_price(input.market_price, input.direction.clone(), false, slippage);
    let size = input.size.abs();
    let formatter = GemPerpetual::new(provider);

    PerpetualConfirmData {
        direction: input.direction,
        margin_type: input.margin_type,
        base_asset: input.base_asset,
        asset_index: input.asset_index,
        price: formatter.format_price(price, input.asset.decimals),
        fiat_value: size * input.market_price,
        size: formatter.format_size(size, input.asset.decimals),
        slippage,
        leverage: input.leverage,
        closing: Some(PerpetualClosingPosition {
            pnl: input.pnl,
            entry_price: input.entry_price,
            initial_margin: initial_margin(input.entry_price, size, input.leverage),
        }),
        market_price: input.market_price,
        margin_amount: input.margin_amount,
        take_profit: None,
        stop_loss: None,
    }
}

pub fn symbol(perpetual: &Perpetual) -> String {
    perpetual.name.clone()
}

pub fn merged_candles(candles: &[ChartCandleStick], update: ChartCandleUpdate, symbol: &str, period: &ChartPeriod) -> Option<Vec<ChartCandleStick>> {
    (!candles.is_empty() && update.coin == symbol && update.interval == candle_interval(period)).then(|| merge_candle(candles, update.candle))
}

fn merge_candle(candles: &[ChartCandleStick], candle: ChartCandleStick) -> Vec<ChartCandleStick> {
    match candles {
        [] => Vec::new(),
        [.., last] if candle.date < last.date => candles.to_vec(),
        [kept @ .., last] if candle.date == last.date => kept.iter().cloned().chain([candle]).collect(),
        [_, kept @ ..] => kept.iter().cloned().chain([candle]).collect(),
    }
}

pub const MARKETS_LIMIT: usize = 100;

pub fn market_query(search: String) -> GemPerpetualMarketQuery {
    GemPerpetualMarketQuery {
        requires_volume: search.is_empty(),
        search,
        limit: MARKETS_LIMIT,
    }
}

pub fn market_view(counts: &GemPerpetualMarketCounts, is_searching: bool, is_query_empty: bool) -> GemPerpetualMarketView {
    let shows_positions = counts.positions > 0;
    let shows_pinned = counts.pinned > 0;
    let shows_markets = counts.markets > 0;
    let sections = [
        (!is_searching, GemPerpetualMarketSection::Header),
        (is_searching && is_query_empty && counts.recents > 0, GemPerpetualMarketSection::Recents),
        (shows_positions, GemPerpetualMarketSection::Positions),
        (shows_pinned, GemPerpetualMarketSection::Pinned),
        (shows_markets, GemPerpetualMarketSection::Markets),
    ]
    .into_iter()
    .filter_map(|(shows, section)| shows.then_some(section))
    .collect();
    let has_rows = !is_searching || shows_positions || shows_pinned || shows_markets;
    GemPerpetualMarketView {
        sections,
        phase: GemListPhase::local(has_rows, empty_state(GemEmptyStateKind::SearchPerpetuals)),
    }
}

pub fn candle_tooltip(candle: &ChartCandleStick, price_decimals: usize) -> GemCandleTooltip {
    GemCandleTooltip {
        prices: vec![
            tooltip_cell(GemCandleTooltipRow::Open, GemFormattedNumber::plain(candle.open, price_decimals)),
            tooltip_cell(GemCandleTooltipRow::High, GemFormattedNumber::plain(candle.high, price_decimals)),
            tooltip_cell(GemCandleTooltipRow::Low, GemFormattedNumber::plain(candle.low, price_decimals)),
            tooltip_cell(GemCandleTooltipRow::Close, GemFormattedNumber::plain(candle.close, price_decimals)),
        ],
        summary: vec![
            tooltip_cell(
                GemCandleTooltipRow::Change,
                GemFormattedNumber::percentage(PriceChangeCalculator::percentage(candle.open, candle.close), GemPercentageStyle::Signed),
            ),
            tooltip_cell(GemCandleTooltipRow::Volume, GemFormattedNumber::usd_abbreviated(candle.volume * candle.close)),
        ]
        .into_iter()
        .filter(|cell| cell.row != GemCandleTooltipRow::Volume || candle.volume > 0.0)
        .collect(),
    }
}

fn tooltip_cell(row: GemCandleTooltipRow, value: GemFormattedNumber) -> GemCandleTooltipCell {
    GemCandleTooltipCell { row, value }
}

pub fn market_row(perpetual: &Perpetual, asset: &Asset) -> PerpetualMarketLine {
    let row = crate::services::assets::rules::price_row(Some(perpetual.price), Some(perpetual.price_percent_change_24h), Currency::USD, GemCurrencyStyle::Short);
    PerpetualMarketLine {
        icon: crate::services::assets::icon::asset_icon(&asset.id),
        asset_id: perpetual.asset_id.clone(),
        title: title(perpetual, asset),
        price: GemPriceRow {
            price: row.price.map(|price| display_price(asset, price.value)),
            ..row
        },
        volume_24h: GemFormattedNumber::usd_abbreviated(perpetual.volume_24h),
        open_interest: GemFormattedNumber::usd_abbreviated(perpetual.open_interest),
        funding_apr: GemFormattedNumber::percentage(funding_apr(perpetual.funding), GemPercentageStyle::Signed),
    }
}

fn title(perpetual: &Perpetual, asset: &Asset) -> String {
    match asset.symbol.is_empty() {
        true => perpetual.name.clone(),
        false => asset.symbol.clone(),
    }
}

pub fn open_row(direction: PerpetualDirection, leverage: u8, size: f64) -> PerpetualOpenLine {
    PerpetualOpenLine {
        position: position_text(&direction, leverage),
        direction_tone: direction_tone(&direction),
        size: (size > 0.0).then(|| GemFormattedNumber::currency(size, Currency::USD, GemCurrencyStyle::Currency)),
    }
}

pub fn position_row(perpetual: &Perpetual, asset: &Asset, position: &PerpetualPosition) -> GemPerpetualPositionRow {
    position_line(perpetual, asset, position).into()
}

fn position_line(perpetual: &Perpetual, asset: &Asset, position: &PerpetualPosition) -> PerpetualPositionLine {
    let (pnl, pnl_tone) = pnl_text(position.pnl, initial_margin(position.entry_price, position.size, position.leverage));
    PerpetualPositionLine {
        icon: crate::services::assets::icon::asset_icon(&asset.id),
        id: position.id.clone(),
        asset_id: perpetual.asset_id.clone(),
        title: title(perpetual, asset),
        position: position_text(&position.direction, position.leverage),
        direction_tone: direction_tone(&position.direction),
        margin: GemFormattedNumber::currency(position.margin_amount, Currency::USD, GemCurrencyStyle::Fiat),
        pnl,
        pnl_tone,
    }
}

pub fn details(perpetual: &Perpetual, asset: &Asset, positions: Vec<PerpetualPosition>, associated_assets: Vec<Asset>, allows_actions: bool) -> GemPerpetualDetails {
    let position = positions.into_iter().next();
    let market = market_row(perpetual, asset);
    GemPerpetualDetails {
        title: market.title.clone(),
        allows_actions,
        sections: [
            position.as_ref().map(|position| GemPerpetualSection::Position { rows: position_details(asset, position) }),
            Some(GemPerpetualSection::Info {
                buttons: perpetual_buttons(perpetual, position.is_some()),
                rows: info_rows(market),
            }),
        ]
        .into_iter()
        .flatten()
        .collect(),
        modify_buttons: modify_buttons(perpetual),
        position_row: position.as_ref().map(|position| position_row(perpetual, asset, position)),
        position,
        associated_assets: associated_assets.into_iter().map(GemPerpetualAssociatedAssetRow::from).collect(),
    }
}

fn position_details(asset: &Asset, position: &PerpetualPosition) -> Vec<GemPerpetualPositionDetail> {
    let amount = |title: GemListRowTitle, amount: GemFormattedNumber, info: Option<GemInfoTopic>| GemListRow::Amount { title, amount, info };
    let label = |title: GemListRowTitle, text: GemLocalizedText, tone: GemValueTone, info: Option<GemInfoTopic>| GemListRow::Label { title, text, tone, info, progress: false };
    let (pnl, pnl_tone) = pnl_text(position.pnl, initial_margin(position.entry_price, position.size, position.leverage));
    let margin = GemLocalizedText::Margin {
        amount: GemFormattedNumber::usd(position.margin_amount),
        margin_type: position.margin_type.clone(),
    };
    let liquidation_price = position.liquidation_price.filter(|price| *price > 0.0).map(|price| {
        amount(
            GemListRowTitle::LiquidationPrice,
            GemFormattedNumber {
                tone: GemValueTone::Neutral,
                ..display_price(asset, price)
            },
            Some(GemInfoTopic::LiquidationPrice),
        )
    });
    let funding = match position.funding {
        Some(funding) => amount(GemListRowTitle::FundingPayments, GemFormattedNumber::signed_usd(funding), Some(GemInfoTopic::FundingPayments)),
        None => label(
            GemListRowTitle::FundingPayments,
            GemLocalizedText::Text { text: EMPTY_VALUE.to_string() },
            GemValueTone::Neutral,
            Some(GemInfoTopic::FundingPayments),
        ),
    };
    [
        (GemPerpetualPositionDetailRow::Pnl, Some(label(GemListRowTitle::Pnl, pnl, pnl_tone, None))),
        (
            GemPerpetualPositionDetailRow::Autoclose,
            Some(GemListRow::Lines {
                title: GemListRowTitle::AutoClose,
                lines: autoclose_lines(asset, position),
                info: Some(GemInfoTopic::AutoClose),
            }),
        ),
        (GemPerpetualPositionDetailRow::Size, Some(amount(GemListRowTitle::Size, GemFormattedNumber::usd(position.size_value), None))),
        (GemPerpetualPositionDetailRow::EntryPrice, Some(amount(GemListRowTitle::EntryPrice, display_price(asset, position.entry_price), None))),
        (GemPerpetualPositionDetailRow::LiquidationPrice, liquidation_price),
        (GemPerpetualPositionDetailRow::Margin, Some(label(GemListRowTitle::Margin, margin, GemValueTone::Plain, None))),
        (GemPerpetualPositionDetailRow::FundingPayments, Some(funding)),
    ]
    .into_iter()
    .filter_map(|(kind, row)| row.map(|row| GemPerpetualPositionDetail { kind, row }))
    .collect()
}

fn autoclose_lines(asset: &Asset, position: &PerpetualPosition) -> Vec<GemLocalizedText> {
    let line = |order: GemTriggerOrder, trigger: &Option<primitives::PerpetualTriggerOrder>| {
        trigger.as_ref().map(|trigger| GemLocalizedText::TriggerOrder {
            order,
            price: Some(display_price(asset, trigger.price)),
        })
    };
    let lines: Vec<GemLocalizedText> = [line(GemTriggerOrder::TakeProfit, &position.take_profit), line(GemTriggerOrder::StopLoss, &position.stop_loss)].into_iter().flatten().collect();
    match lines.is_empty() {
        true => vec![GemLocalizedText::Text { text: EMPTY_VALUE.to_string() }],
        false => lines,
    }
}

fn info_rows(row: PerpetualMarketLine) -> Vec<GemListRow> {
    vec![
        GemListRow::Amount {
            title: GemListRowTitle::DailyVolume,
            amount: row.volume_24h,
            info: None,
        },
        GemListRow::Amount {
            title: GemListRowTitle::OpenInterest,
            amount: row.open_interest,
            info: Some(GemInfoTopic::OpenInterest),
        },
        GemListRow::Amount {
            title: GemListRowTitle::FundingApr,
            amount: row.funding_apr,
            info: Some(GemInfoTopic::FundingApr),
        },
    ]
}

fn perpetual_buttons(perpetual: &Perpetual, has_position: bool) -> Vec<GemPerpetualButtonRow> {
    match (has_position, perpetual.is_enabled) {
        (true, _) => button_rows(&[GemPerpetualButton::Modify, GemPerpetualButton::Close]),
        (false, true) => button_rows(&[GemPerpetualButton::Long, GemPerpetualButton::Short]),
        (false, false) => Vec::new(),
    }
}

fn modify_buttons(perpetual: &Perpetual) -> Vec<GemPerpetualButtonRow> {
    match perpetual.is_enabled {
        true => button_rows(&[GemPerpetualButton::Increase, GemPerpetualButton::Reduce, GemPerpetualButton::Leverage]),
        false => button_rows(&[GemPerpetualButton::Reduce]),
    }
}

fn button_rows(buttons: &[GemPerpetualButton]) -> Vec<GemPerpetualButtonRow> {
    buttons.iter().map(|button| GemPerpetualButtonRow { button: *button, tone: button_tone(button) }).collect()
}

fn button_tone(button: &GemPerpetualButton) -> GemValueTone {
    match button {
        GemPerpetualButton::Long => GemValueTone::Positive,
        GemPerpetualButton::Short | GemPerpetualButton::Close | GemPerpetualButton::Reduce => GemValueTone::Negative,
        GemPerpetualButton::Modify | GemPerpetualButton::Increase | GemPerpetualButton::Leverage => GemValueTone::Neutral,
    }
}

pub fn changed_perpetuals(data: Vec<PerpetualData>, stored: &[Perpetual]) -> Vec<PerpetualData> {
    data.into_iter().filter(|data| !stored.contains(&data.perpetual)).collect()
}

pub fn market_changed(market: &PerpetualMarketData, stored: &[Perpetual]) -> bool {
    !stored.iter().any(|perpetual| {
        perpetual.name == market.coin
            && perpetual.price == market.price
            && perpetual.price_percent_change_24h == market.price_percent_change_24h
            && perpetual.open_interest == market.open_interest
            && perpetual.volume_24h == market.volume_24h
            && perpetual.funding == market.funding
    })
}

pub fn changed_perpetual_prices(prices: HashMap<String, f64>, stored: &[Perpetual]) -> Vec<PerpetualPrice> {
    stored
        .iter()
        .filter_map(|perpetual| {
            let price = *prices.get(&perpetual.name).filter(|price| **price != perpetual.price)?;
            let prev_day_price = perpetual.price - PriceChangeCalculator::amount(perpetual.price_percent_change_24h, perpetual.price);
            Some(PerpetualPrice {
                coin: perpetual.name.clone(),
                price,
                price_percent_change_24h: PriceChangeCalculator::percentage(prev_day_price, price),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::amount::{GemAmountPerpetualPosition, GemAmountType, rules::perpetual_amount_type};
    use crate::services::assets::model::GemHeaderButtonKind;
    use crate::services::perpetual::model::GemPerpetualMarketSession;
    use num_bigint::BigInt;
    use num_bigint::BigUint;
    use primitives::PerpetualTriggerOrder;
    use primitives::TransactionInputType;
    use primitives::known_assets::{ARBITRUM_USDC, HYPERCORE_SPOT_USDC};

    #[test]
    fn test_the_balance_header_names_the_asset_each_button_moves() {
        let Some(GemHeaderActions::Buttons { buttons }) = balance_header(None, WalletType::Multicoin, true).actions else {
            panic!("a funded wallet shows the buttons")
        };

        assert_eq!(
            buttons.into_iter().map(|button| button.action).collect::<Vec<_>>(),
            vec![GemHeaderButtonAction::Withdraw { asset: HYPERCORE_PERPETUAL_USDC.clone() }, GemHeaderButtonAction::Deposit],
            "a withdrawal leaves the perpetual account, not the chain"
        );
    }

    #[test]
    fn test_deposit_target() {
        let assets = vec![ARBITRUM_USDC.clone(), HYPERCORE_SPOT_USDC.clone()];
        let amount = |asset: &Asset| GemPerpetualDepositTarget::Amount { asset: asset.clone() };

        assert_eq!(deposit_target(assets.clone(), &[ARBITRUM_USDC.id.clone(), HYPERCORE_SPOT_USDC.id.clone()]), GemPerpetualDepositTarget::SelectAsset);
        assert_eq!(deposit_target(assets.clone(), std::slice::from_ref(&HYPERCORE_SPOT_USDC.id)), amount(&HYPERCORE_SPOT_USDC), "a choice of one is no choice");
        assert_eq!(deposit_target(assets, &[]), amount(&ARBITRUM_USDC), "with nothing to deposit, the Arbitrum USDC amount shows the zero balance");
    }

    #[test]
    fn test_each_button_carries_the_tone_it_is_drawn_in() {
        let tones: Vec<(GemPerpetualButton, GemValueTone)> = button_rows(&[
            GemPerpetualButton::Long,
            GemPerpetualButton::Short,
            GemPerpetualButton::Modify,
            GemPerpetualButton::Close,
            GemPerpetualButton::Increase,
            GemPerpetualButton::Reduce,
            GemPerpetualButton::Leverage,
        ])
        .into_iter()
        .map(|row| (row.button, row.tone))
        .collect();

        assert_eq!(
            tones,
            vec![
                (GemPerpetualButton::Long, GemValueTone::Positive),
                (GemPerpetualButton::Short, GemValueTone::Negative),
                (GemPerpetualButton::Modify, GemValueTone::Neutral),
                (GemPerpetualButton::Close, GemValueTone::Negative),
                (GemPerpetualButton::Increase, GemValueTone::Neutral),
                (GemPerpetualButton::Reduce, GemValueTone::Negative),
                (GemPerpetualButton::Leverage, GemValueTone::Neutral),
            ]
        );
    }

    #[test]
    fn test_the_perpetual_screen_names_its_sections_rows_and_buttons_from_the_position() {
        let perpetual = Perpetual::mock();
        let asset = Asset::mock();
        let position = PerpetualPosition::mock();
        let modify_buttons = button_rows(&[GemPerpetualButton::Increase, GemPerpetualButton::Reduce, GemPerpetualButton::Leverage]);

        assert_eq!(
            details(&perpetual, &asset, vec![], vec![Asset::mock()], true),
            GemPerpetualDetails {
                title: market_row(&perpetual, &asset).title,
                allows_actions: true,
                sections: vec![GemPerpetualSection::Info {
                    buttons: button_rows(&[GemPerpetualButton::Long, GemPerpetualButton::Short]),
                    rows: info_rows(market_row(&perpetual, &asset)),
                }],
                modify_buttons: modify_buttons.clone(),
                position: None,
                position_row: None,
                associated_assets: vec![GemPerpetualAssociatedAssetRow::from(Asset::mock())],
            }
        );
        assert_eq!(
            details(&perpetual, &asset, vec![position.clone()], vec![], true),
            GemPerpetualDetails {
                title: market_row(&perpetual, &asset).title,
                allows_actions: true,
                sections: vec![
                    GemPerpetualSection::Position { rows: position_details(&asset, &position) },
                    GemPerpetualSection::Info {
                        buttons: button_rows(&[GemPerpetualButton::Modify, GemPerpetualButton::Close]),
                        rows: info_rows(market_row(&perpetual, &asset)),
                    },
                ],
                modify_buttons,
                position_row: Some(position_row(&perpetual, &asset, &position)),
                position: Some(position),
                associated_assets: vec![],
            }
        );
        let delisted = Perpetual { is_enabled: false, ..Perpetual::mock() };
        assert_eq!(
            details(&delisted, &asset, vec![], vec![], true).sections,
            vec![GemPerpetualSection::Info {
                buttons: vec![],
                rows: info_rows(market_row(&delisted, &asset)),
            }],
            "a delisted market cannot be traded"
        );
        assert_eq!(
            details(&delisted, &asset, vec![PerpetualPosition::mock()], vec![], true).modify_buttons,
            button_rows(&[GemPerpetualButton::Reduce]),
            "a position on a delisted market can only be reduced"
        );

        let detail_kinds = |position: &PerpetualPosition| position_details(&asset, position).into_iter().map(|detail| detail.kind).collect::<Vec<_>>();

        let without_liquidation = PerpetualPosition {
            liquidation_price: Some(0.0),
            ..PerpetualPosition::mock()
        };
        assert!(
            !detail_kinds(&without_liquidation).contains(&GemPerpetualPositionDetailRow::LiquidationPrice),
            "a zero liquidation price is no liquidation price"
        );
        let unliquidatable = PerpetualPosition {
            liquidation_price: None,
            ..PerpetualPosition::mock()
        };
        assert!(!detail_kinds(&unliquidatable).contains(&GemPerpetualPositionDetailRow::LiquidationPrice));
        let liquidatable = PerpetualPosition {
            liquidation_price: Some(1.0),
            ..without_liquidation
        };
        assert_eq!(
            detail_kinds(&liquidatable),
            vec![
                GemPerpetualPositionDetailRow::Pnl,
                GemPerpetualPositionDetailRow::Autoclose,
                GemPerpetualPositionDetailRow::Size,
                GemPerpetualPositionDetailRow::EntryPrice,
                GemPerpetualPositionDetailRow::LiquidationPrice,
                GemPerpetualPositionDetailRow::Margin,
                GemPerpetualPositionDetailRow::FundingPayments,
            ]
        );
    }

    #[test]
    fn test_market_sections_hide_recents_mid_search_and_answer_empty_only_while_searching() {
        let counts = GemPerpetualMarketCounts {
            positions: 0,
            pinned: 0,
            markets: 0,
            recents: 2,
        };
        let empty = GemListPhase::Empty {
            state: empty_state(GemEmptyStateKind::SearchPerpetuals),
        };

        assert_eq!(
            market_view(&counts, true, true),
            GemPerpetualMarketView {
                sections: vec![GemPerpetualMarketSection::Recents],
                phase: empty.clone()
            }
        );
        assert_eq!(market_view(&counts, true, false), GemPerpetualMarketView { sections: vec![], phase: empty });
        assert_eq!(
            market_view(&counts, false, true),
            GemPerpetualMarketView {
                sections: vec![GemPerpetualMarketSection::Header],
                phase: GemListPhase::Rows
            },
            "the balance header shows only outside a search, and nothing there is empty"
        );

        let listed = GemPerpetualMarketCounts {
            positions: 1,
            pinned: 2,
            markets: 3,
            recents: 0,
        };
        assert_eq!(
            market_view(&listed, true, true),
            GemPerpetualMarketView {
                sections: vec![GemPerpetualMarketSection::Positions, GemPerpetualMarketSection::Pinned, GemPerpetualMarketSection::Markets],
                phase: GemListPhase::Rows
            }
        );
    }

    #[test]
    fn test_market_session_trims_the_query_and_keeps_recents_until_one_is_typed() {
        let recents = || vec![AssetId::from_chain(Chain::Bitcoin), AssetId::from_chain(Chain::Ethereum)];
        let view = |session: &GemPerpetualMarketSession| session.view(vec![], vec![], vec![], recents());
        let searching = GemPerpetualMarketSession::default().on_searching_changed(true);

        assert_eq!(view(&searching).sections, vec![GemPerpetualMarketSection::Recents]);
        assert!(matches!(view(&searching).phase, GemListPhase::Empty { .. }));
        assert_eq!(view(&searching.on_query_changed("  ".to_string())), view(&searching));
        assert_eq!(searching.on_query_changed(" btc ".to_string()).search_query(), "btc");
        assert_eq!(view(&searching.on_query_changed(" btc ".to_string())).sections, Vec::<GemPerpetualMarketSection>::new());
        assert_eq!(view(&GemPerpetualMarketSession::default()).sections, vec![GemPerpetualMarketSection::Header]);
        assert_eq!(
            searching.view(vec!["position".to_string()], vec![], vec![primitives::Perpetual::mock().id], vec![]).sections,
            vec![GemPerpetualMarketSection::Positions, GemPerpetualMarketSection::Markets],
            "each list the screen observed counts once"
        );
    }

    #[test]
    fn test_leverage_selection() {
        let market = Perpetual { max_leverage: 10, ..Perpetual::mock() };
        let selection = |leverage: u8| leverage_selection(&market, Some(PerpetualPosition { leverage, ..PerpetualPosition::mock() })).unwrap();

        assert_eq!(
            selection(5),
            GemLeverageSelection {
                options: [1, 2, 3, 5, 10].map(leverage_option).to_vec(),
                selected: leverage_option(5),
            },
            "every leverage up to the market maximum, the position's own checked"
        );
        assert_eq!(
            selection(7),
            GemLeverageSelection {
                options: [1, 2, 3, 5, 7, 10].map(leverage_option).to_vec(),
                selected: leverage_option(7),
            },
            "a leverage set outside the app is offered where it sorts, so the checked row is the position's own"
        );
        assert!(leverage_selection(&market, None).is_err(), "changing leverage needs a position");
    }

    #[test]
    fn test_leverage_transfer() {
        let market = Perpetual {
            identifier: "7".to_string(),
            ..Perpetual::mock()
        };
        let asset = Asset::from_chain(Chain::HyperCore);
        let held = PerpetualPosition {
            leverage: 5,
            margin_type: PerpetualMarginType::Isolated,
            ..PerpetualPosition::mock()
        };
        let modify = |leverage: u8| {
            leverage_transfer(&market, &asset, Some(held.clone()), leverage).map(|transfer| {
                transfer.map(|transfer| match transfer.input_type {
                    TransactionInputType::Perpetual {
                        perpetual_type: PerpetualType::Modify { data },
                        ..
                    } => (data.asset_index, data.base_asset.id, data.modify_types),
                    input_type => panic!("expected a modify, got {input_type:?}"),
                })
            })
        };

        assert_eq!(
            modify(10).unwrap(),
            Some((
                7,
                HYPERCORE_PERPETUAL_USDC.id.clone(),
                vec![PerpetualModifyPositionType::Leverage {
                    leverage: 10,
                    margin_type: PerpetualMarginType::Isolated,
                }]
            )),
            "Hyperliquid refuses a margin type change on an open position, so the position keeps its own"
        );
        assert_eq!(modify(5).unwrap(), None, "picking the leverage the position already has sends nothing");
        assert!(modify(0).is_err());
        assert!(modify(21).is_err(), "nothing above the market maximum is signed");
        assert!(leverage_transfer(&market, &asset, None, 10).is_err(), "changing leverage needs a position");
    }

    #[test]
    fn test_modify_row() {
        let asset = Asset::mock_perpetual();
        let autoclose = PerpetualModifyConfirmData::mock(vec![PerpetualModifyPositionType::mock_tpsl(Some("65000"), None)], None, None);

        assert_eq!(
            modify_row(&asset, &PerpetualModifyConfirmData::mock(vec![PerpetualModifyPositionType::mock_leverage(10)], None, None)),
            Some(GemListRow::Amount {
                title: GemListRowTitle::Leverage,
                amount: GemFormattedNumber::leverage(10.0),
                info: None,
            })
        );
        assert_eq!(modify_row(&asset, &autoclose), autoclose_row(&asset, &autoclose), "an auto close change reads as its trigger prices");
    }

    #[test]
    fn test_autoclose_row_reads_new_prices_and_cleared_orders() {
        let row = |lines: Vec<GemLocalizedText>| GemListRow::Lines {
            title: GemListRowTitle::AutoClose,
            lines,
            info: None,
        };
        let order = |order: GemTriggerOrder, price: Option<f64>| GemLocalizedText::TriggerOrder {
            order,
            price: price.map(|price| GemFormattedNumber::usd(price).with_places(0)),
        };
        let asset = Asset::mock_perpetual();

        assert_eq!(
            autoclose_row(&asset, &PerpetualModifyConfirmData::mock(vec![PerpetualModifyPositionType::mock_tpsl(Some("65000"), Some("55000"))], None, None,)),
            Some(row(vec![order(GemTriggerOrder::TakeProfit, Some(65000.0)), order(GemTriggerOrder::StopLoss, Some(55000.0))]))
        );
        assert_eq!(
            autoclose_row(&asset, &PerpetualModifyConfirmData::mock(vec![PerpetualModifyPositionType::mock_cancel(vec![111, 222])], Some(111), Some(222),)),
            Some(row(vec![order(GemTriggerOrder::TakeProfit, None), order(GemTriggerOrder::StopLoss, None)])),
            "a cleared order reads as an empty price"
        );
        assert_eq!(
            autoclose_row(
                &asset,
                &PerpetualModifyConfirmData::mock(vec![PerpetualModifyPositionType::mock_tpsl(Some("70000"), None), PerpetualModifyPositionType::mock_cancel(vec![111]),], Some(111), None,)
            ),
            Some(row(vec![order(GemTriggerOrder::TakeProfit, Some(70000.0))])),
            "a replaced order is not a cleared one"
        );
        assert_eq!(
            autoclose_row(&asset, &PerpetualModifyConfirmData::mock(vec![PerpetualModifyPositionType::mock_tpsl(None, Some("50000"))], None, None)),
            Some(row(vec![order(GemTriggerOrder::StopLoss, Some(50000.0))]))
        );

        assert!(autoclose_row(&asset, &PerpetualModifyConfirmData::mock(vec![], None, None)).is_none());
        assert!(
            autoclose_row(&asset, &PerpetualModifyConfirmData::mock(vec![PerpetualModifyPositionType::mock_cancel(vec![999])], Some(111), None)).is_none(),
            "cancelling an unrelated order leaves nothing to show"
        );
    }

    #[test]
    fn test_position_details_carry_finished_values() {
        let position = PerpetualPosition {
            pnl: 5.0,
            margin_amount: 25.0,
            funding: Some(-1.5),
            take_profit: Some(primitives::PerpetualTriggerOrder {
                price: 120.0,
                order_type: primitives::PerpetualOrderType::Market,
                order_id: "1".to_string(),
            }),
            ..PerpetualPosition::mock()
        };
        let asset = Asset::mock_perpetual();
        let row = |kind: GemPerpetualPositionDetailRow| position_details(&asset, &position).into_iter().find(|detail| detail.kind == kind).unwrap().row;

        assert_eq!(
            row(GemPerpetualPositionDetailRow::Pnl),
            GemListRow::Label {
                title: GemListRowTitle::Pnl,
                text: GemLocalizedText::Pnl {
                    amount: GemFormattedNumber::signed_usd(5.0),
                    percent: GemFormattedNumber::percentage(25.0, GemPercentageStyle::Signed),
                },
                tone: GemValueTone::Positive,
                info: None,
                progress: false,
            }
        );
        assert_eq!(
            row(GemPerpetualPositionDetailRow::Autoclose),
            GemListRow::Lines {
                title: GemListRowTitle::AutoClose,
                lines: vec![GemLocalizedText::TriggerOrder {
                    order: GemTriggerOrder::TakeProfit,
                    price: Some(GemFormattedNumber::usd(120.0).with_places(2)),
                }],
                info: Some(GemInfoTopic::AutoClose),
            }
        );
        assert_eq!(
            row(GemPerpetualPositionDetailRow::FundingPayments),
            GemListRow::Amount {
                title: GemListRowTitle::FundingPayments,
                amount: GemFormattedNumber::signed_usd(-1.5),
                info: Some(GemInfoTopic::FundingPayments),
            }
        );
        assert!(matches!(
            row(GemPerpetualPositionDetailRow::Margin),
            GemListRow::Label {
                text: GemLocalizedText::Margin { margin_type: PerpetualMarginType::Cross, .. },
                ..
            }
        ));
        assert_eq!(
            position_details(&asset, &PerpetualPosition::mock())
                .into_iter()
                .find(|detail| detail.kind == GemPerpetualPositionDetailRow::Autoclose)
                .map(|detail| detail.row),
            Some(GemListRow::Lines {
                title: GemListRowTitle::AutoClose,
                lines: vec![GemLocalizedText::Text { text: "-".to_string() }],
                info: Some(GemInfoTopic::AutoClose),
            }),
            "no trigger orders read as an empty value"
        );
    }

    #[test]
    fn test_perpetual_collateral_counts_only_in_standard_mode() {
        assert!(!spot_is_perpetual_collateral(PerpetualAccountMode::Standard));
        assert!(spot_is_perpetual_collateral(PerpetualAccountMode::Unified));
    }

    #[test]
    fn test_chart_layout_pads_the_candle_range() {
        let candles = [ChartCandleStick::mock_range(9.0, 12.0), ChartCandleStick::mock_range(10.0, 13.0)];
        let layout = chart_layout(&candles, &candles[1], None, 2);

        assert!(layout.price_low < 9.0 && layout.price_low >= 9.0 * CHART_RANGE_FLOOR_FRACTION);
        assert!(layout.price_high > 13.0);
        assert!(layout.lines.is_empty());
    }

    #[test]
    fn test_chart_levels() {
        let values = |levels: Vec<GemFormattedNumber>| levels.iter().map(|level| (level.value * 1e6).round() / 1e6).collect::<Vec<_>>();

        assert_eq!(values(chart_levels(0.0, 33.0, 40.0, 2)), vec![1.5, 11.5, 21.5, 31.5], "the candles' low and high and the thirds between, inside the padding");
        assert_eq!(values(chart_levels(0.0, 33.0, 31.0, 2)), vec![1.5, 11.5, 21.5], "a level within the current price label's height is left out");
        assert_eq!(values(chart_levels(0.0, 33.0, 12.0, 2)), vec![1.5, 21.5, 31.5]);
        let candles = [ChartCandleStick::mock_range(10.0, 20.0)];
        let layout = chart_layout(&candles, &candles[0], None, 2);
        assert_eq!(values(layout.levels), vec![10.0, 13.333333, 16.666667], "the layout carries the settled levels so drawing needs no callback into core");
    }

    #[test]
    fn test_chart_layout() {
        let quiet = ChartCandleStick {
            volume: 3.0,
            ..ChartCandleStick::mock_range(9.0, 12.0)
        };
        let busy = ChartCandleStick { volume: 12.0, ..quiet };
        let silent = [ChartCandleStick { volume: 0.0, ..quiet }];

        assert_eq!(chart_layout(&[quiet.clone(), busy, quiet.clone()], &quiet, None, 2).volume_high, 12.0, "the volume axis reaches the busiest candle");
        assert_eq!(chart_layout(&silent, &silent[0], None, 2).volume_high, 0.0, "no volume, no bars");
    }

    #[test]
    fn test_chart_layout_colours_each_candle_by_its_move() {
        let rising = ChartCandleStick::mock_range(9.0, 12.0);
        let falling = ChartCandleStick { open: 12.0, close: 9.0, ..rising };
        let flat = ChartCandleStick { open: 10.0, close: 10.0, ..rising };

        let candles = [rising, falling, flat];
        let layout = chart_layout(&candles, &candles[2], None, 2);

        assert_eq!(layout.tones, vec![GemValueTone::Positive, GemValueTone::Negative, GemValueTone::Neutral]);
    }

    #[test]
    fn test_chart_layout_keeps_the_lines_near_the_candles_sorted_and_inside_the_range() {
        let mut open = PerpetualPosition::mock();
        open.entry_price = 14.0;
        open.stop_loss = Some(PerpetualTriggerOrder::mock(8.0));
        open.take_profit = Some(PerpetualTriggerOrder::mock(100.0));
        open.liquidation_price = Some(1.0);

        let candles = [ChartCandleStick::mock_range(9.0, 13.0)];
        let layout = chart_layout(&candles, &candles[0], Some(&open), 2);
        let lines: Vec<(GemPerpetualChartLineKind, f64)> = layout.lines.iter().map(|line| (line.kind, line.price.value)).collect();

        assert_eq!(lines, vec![(GemPerpetualChartLineKind::StopLoss, 8.0), (GemPerpetualChartLineKind::Entry, 14.0)]);
        assert!(layout.price_low <= 8.0 && layout.price_high >= 14.0);
    }

    #[test]
    fn test_chart_layout_levels_the_labels_that_would_overlap() {
        let mut open = PerpetualPosition::mock();
        open.entry_price = 121.0;
        open.take_profit = Some(PerpetualTriggerOrder::mock(180.0));
        open.liquidation_price = Some(120.0);

        let candles = [ChartCandleStick::mock_range(100.0, 200.0)];
        let layout = chart_layout(&candles, &candles[0], Some(&open), 2);
        let levels: Vec<(GemPerpetualChartLineKind, usize)> = layout.lines.iter().map(|line| (line.kind, line.overlap_level)).collect();

        assert_eq!(levels, vec![(GemPerpetualChartLineKind::Liquidation, 0), (GemPerpetualChartLineKind::Entry, 1), (GemPerpetualChartLineKind::TakeProfit, 0)]);
    }

    #[test]
    fn test_chart_layout_keeps_a_measurable_range_for_flat_and_negative_series() {
        let flat = [ChartCandleStick::mock_range(100.0, 100.0)];
        let flat = chart_layout(&flat, &flat[0], None, 2);
        assert!(flat.price_low < flat.price_high);

        let negative = [ChartCandleStick::mock_range(-10.0, -5.0)];
        let negative = chart_layout(&negative, &negative[0], None, 2);
        assert!(negative.price_low < -10.0);
    }

    #[test]
    fn test_chart_lines_show_the_prices_a_position_has() {
        let mut open = PerpetualPosition::mock();
        open.entry_price = 100.0;
        open.take_profit = Some(PerpetualTriggerOrder::mock(120.0));
        open.stop_loss = Some(PerpetualTriggerOrder::mock(90.0));
        open.liquidation_price = Some(80.0);
        let kinds: Vec<(GemPerpetualChartLineKind, f64)> = chart_lines(&open);
        assert_eq!(
            kinds,
            vec![
                (GemPerpetualChartLineKind::Entry, 100.0),
                (GemPerpetualChartLineKind::TakeProfit, 120.0),
                (GemPerpetualChartLineKind::StopLoss, 90.0),
                (GemPerpetualChartLineKind::Liquidation, 80.0),
            ]
        );

        let mut bare = PerpetualPosition::mock();
        bare.liquidation_price = Some(0.0);
        assert_eq!(chart_lines(&bare).len(), 1, "a zero liquidation price and missing orders draw only the entry line");
    }

    #[test]
    fn test_markets_stale_after_an_hour_or_when_never_synced() {
        let scheduled = GemMarketsRefreshTrigger::Scheduled;
        assert!(scheduled.should_sync_markets(None, 10_000));
        assert!(!scheduled.should_sync_markets(Some(10_000 - 3_599), 10_000));
        assert!(scheduled.should_sync_markets(Some(10_000 - 3_600), 10_000));
    }

    #[test]
    fn test_a_user_requested_refresh_syncs_markets_that_a_scheduled_one_would_skip() {
        let just_synced = Some(10_000 - 1);

        assert!(!GemMarketsRefreshTrigger::Scheduled.should_sync_markets(just_synced, 10_000));
        assert!(GemMarketsRefreshTrigger::UserRequested.should_sync_markets(just_synced, 10_000));
    }

    #[test]
    fn test_a_candle_tooltip_quotes_volume_in_the_close_price() {
        let candle = ChartCandleStick {
            date: DateTime::now(),
            open: 100.0,
            high: 120.0,
            low: 90.0,
            close: 110.0,
            volume: 2.0,
        };
        let tooltip = candle_tooltip(&candle, 2);

        assert_eq!(
            tooltip.prices.iter().map(|cell| cell.row).collect::<Vec<_>>(),
            vec![GemCandleTooltipRow::Open, GemCandleTooltipRow::High, GemCandleTooltipRow::Low, GemCandleTooltipRow::Close]
        );
        assert_eq!(tooltip.summary.iter().map(|cell| cell.row).collect::<Vec<_>>(), vec![GemCandleTooltipRow::Change, GemCandleTooltipRow::Volume]);
        assert_eq!(tooltip.prices[1].value, GemFormattedNumber::plain(120.0, 2));
        assert_eq!(tooltip.summary[0].value, GemFormattedNumber::percentage(10.0, GemPercentageStyle::Signed));
        assert_eq!(tooltip.summary[1].value, GemFormattedNumber::usd_abbreviated(220.0));

        let flat = candle_tooltip(&ChartCandleStick { open: 0.0, ..candle }, 2);

        assert_eq!(flat.summary[0].value, GemFormattedNumber::percentage(0.0, GemPercentageStyle::Signed), "an open of nothing has no percentage to quote");
    }

    #[test]
    fn test_a_market_row_hides_a_price_it_does_not_have() {
        let priced = Perpetual { price: 1.4251, ..Perpetual::mock() };
        let unpriced = Perpetual { price: 0.0, ..priced.clone() };

        let asset = Asset::mock_perpetual();

        assert_eq!(market_row(&priced, &asset).title, asset.symbol);
        assert_eq!(
            market_row(&priced, &asset).price,
            GemPriceRow {
                price: Some(GemFormattedNumber::usd(1.4251).with_places(4)),
                change: Some(GemFormattedNumber::percentage(priced.price_percent_change_24h, GemPercentageStyle::Signed).toned()),
            },
            "the row reads the price in the market's Hyperliquid places, as the chart does"
        );
        assert_eq!(market_row(&unpriced, &asset).price.price, None);
    }

    #[test]
    fn test_rows_carry_the_market_asset_and_the_position_id() {
        let perpetual = Perpetual::mock();
        let asset = Asset::from_chain(Chain::HyperCore);
        let position = PerpetualPosition::mock();

        assert_eq!(market_row(&perpetual, &asset).asset_id, perpetual.asset_id);
        let row = position_row(&perpetual, &asset, &position);
        assert_eq!(row.asset_id, perpetual.asset_id);
        assert_eq!(row.id, position.id);
    }

    #[test]
    fn test_info_rows_carry_the_market_values_and_explain_open_interest_and_funding() {
        let row = market_row(&Perpetual::mock(), &Asset::from_chain(Chain::HyperCore));

        let rows = info_rows(row.clone());

        assert_eq!(
            rows,
            vec![
                GemListRow::Amount {
                    title: GemListRowTitle::DailyVolume,
                    amount: row.volume_24h,
                    info: None,
                },
                GemListRow::Amount {
                    title: GemListRowTitle::OpenInterest,
                    amount: row.open_interest,
                    info: Some(GemInfoTopic::OpenInterest),
                },
                GemListRow::Amount {
                    title: GemListRowTitle::FundingApr,
                    amount: row.funding_apr,
                    info: Some(GemInfoTopic::FundingApr),
                },
            ]
        );
    }

    #[test]
    fn test_a_market_row_titles_the_market_with_its_asset_symbol() {
        let market = Perpetual {
            name: "xyz:NVDA".to_string(),
            ..Perpetual::mock()
        };
        let asset = Asset {
            symbol: "NVDA".to_string(),
            ..Asset::from_chain(Chain::HyperCore)
        };

        assert_eq!(market_row(&market, &asset).title, "NVDA", "a HIP-3 market reads as its ticker, not its dex coin");
        assert_eq!(market_row(&market, &Asset { symbol: String::new(), ..asset }).title, "xyz:NVDA");
    }

    #[test]
    fn test_a_market_row_abbreviates_its_volume_and_open_interest_in_usd() {
        let row = market_row(
            &Perpetual {
                volume_24h: 1_500_000.0,
                open_interest: 5_250_000.0,
                ..Perpetual::mock()
            },
            &Asset::from_chain(Chain::HyperCore),
        );

        for number in [&row.volume_24h, &row.open_interest] {
            assert_eq!(number.unit, crate::formatted_number::GemNumberUnit::Currency { code: "USD".to_string() });
            assert_eq!(number.display, crate::formatted_number::GemNumberDisplay::Abbreviated);
        }
        assert_eq!(row.volume_24h.value, 1_500_000.0);
        assert_eq!(row.open_interest.value, 5_250_000.0);
    }

    #[test]
    fn test_a_market_row_annualizes_the_hourly_funding_as_a_signed_percent() {
        let row = |funding: f64| market_row(&Perpetual { funding, ..Perpetual::mock() }, &Asset::from_chain(Chain::HyperCore));

        assert_eq!(row(0.0013).funding_apr, GemFormattedNumber::percentage(funding_apr(0.0013), GemPercentageStyle::Signed));
        assert_eq!(row(0.0013).funding_apr.notation, crate::formatted_number::GemNumberNotation::Signed);
        assert!((row(0.0013).funding_apr.value - 11.388).abs() < 0.001);
        assert!((row(-0.0004).funding_apr.value + 3.504).abs() < 0.001);
    }

    #[test]
    fn test_an_opening_position_reads_the_same_way_a_held_one_does() {
        let opening = open_row(PerpetualDirection::Short, 5, 1_000.0);
        let held = PerpetualPosition {
            leverage: 5,
            direction: PerpetualDirection::Short,
            ..PerpetualPosition::mock()
        };
        let holding = position_line(&Perpetual::mock(), &Asset::from_chain(Chain::HyperCore), &held);

        assert_eq!(opening.position, holding.position, "a position about to open is labelled like one already open");
        assert_eq!(opening.direction_tone, holding.direction_tone);
        assert_eq!(opening.size.expect("a sized order shows its size").value, 1_000.0);
        assert_eq!(open_row(PerpetualDirection::Long, 1, 0.0).size, None, "an order with no size yet shows none");
    }

    #[test]
    fn test_a_held_position_hides_its_figures_with_the_balance_and_an_opening_one_does_not() {
        use crate::services::assets::model::GemAssetItemTrailing;
        let held = position_row(&Perpetual::mock(), &Asset::from_chain(Chain::HyperCore), &PerpetualPosition::mock()).row;
        assert!(held.masks_balance);
        assert!(matches!(held.trailing, GemAssetItemTrailing::Value { extra: Some(_), .. }), "the margin trails with the change");

        let opening = super::super::model::perpetual_open_row(Perpetual::mock().asset_id, "BTC".to_string(), PerpetualDirection::Long, 5, 0.0);
        assert!(!opening.masks_balance);
        assert_eq!(opening.trailing, GemAssetItemTrailing::None, "an order with no size yet trails with nothing");
    }

    #[test]
    fn test_a_position_row_falls_back_to_the_market_name_when_the_asset_has_no_symbol() {
        let market = Perpetual::mock();
        let mut held = PerpetualPosition::mock();
        held.leverage = 40;
        let symboled = Asset::from_chain(Chain::HyperCore);
        let unsymboled = Asset { symbol: String::new(), ..symboled.clone() };

        assert_eq!(position_line(&market, &symboled, &held).title, symboled.symbol);
        assert_eq!(position_line(&market, &unsymboled, &held).title, "BTC");
        assert_eq!(position_line(&market, &symboled, &held).position, position_text(&held.direction, 40));
    }

    #[test]
    fn test_a_position_row_carries_its_margin_its_change_and_its_label() {
        let market = Perpetual::mock();
        let held = PerpetualPosition {
            leverage: 5,
            margin_amount: 0.5432,
            pnl: -0.25,
            direction: PerpetualDirection::Short,
            ..PerpetualPosition::mock()
        };

        let row = position_line(&market, &Asset::from_chain(Chain::HyperCore), &held);

        assert_eq!(row.margin.value, 0.5432);
        assert_eq!(row.margin.unit, crate::formatted_number::GemNumberUnit::Currency { code: "USD".to_string() });
        assert_eq!(row.pnl_tone, GemValueTone::Negative, "a losing position reads as a loss on both apps");
        assert_eq!(row.direction_tone, GemValueTone::Negative, "a short reads red on both apps");
        assert_eq!(
            row.pnl,
            GemLocalizedText::Pnl {
                amount: GemFormattedNumber::signed_usd(-0.25),
                percent: GemFormattedNumber::percentage(-1.25, GemPercentageStyle::Signed),
            },
            "the percent is the return on the margin the position opened with, as Hyperliquid and Auto Close read it"
        );
        assert_eq!(
            row.position,
            GemLocalizedText::Position {
                direction: PerpetualDirection::Short,
                leverage: GemFormattedNumber::leverage(5.0)
            },
            "the label is one value, not a direction and a leverage each app joins"
        );
    }

    #[test]
    fn test_position_action_reads_the_market_for_an_open_and_the_position_otherwise() {
        let market = Perpetual {
            identifier: "7".to_string(),
            is_isolated_only: false,
            ..Perpetual::mock()
        };
        let asset = Asset::from_chain(Chain::HyperCore);
        let mut held = PerpetualPosition::mock();
        held.direction = PerpetualDirection::Short;
        held.leverage = 5;
        held.margin_amount = 2.5;
        let open_long = GemPerpetualPositionKind::Open { direction: PerpetualDirection::Long };

        let open = position_action(&market, &asset, None, open_long.clone(), PerpetualMarginType::Isolated).unwrap();
        let GemPerpetualPositionAction::Open { data } = &open else { panic!("expected an open") };
        assert_eq!((data.asset_index, data.leverage, &data.direction, &data.margin_type), (7, 20, &PerpetualDirection::Long, &PerpetualMarginType::Isolated));
        assert_eq!(data.base_asset.id, HYPERCORE_PERPETUAL_USDC.id);

        let opened_margin = |market: &Perpetual, margin_type: PerpetualMarginType| match position_action(market, &asset, None, open_long.clone(), margin_type).unwrap() {
            GemPerpetualPositionAction::Open { data } => data.margin_type,
            action => panic!("expected an open, got {action:?}"),
        };
        let isolated_only = Perpetual { is_isolated_only: true, ..market.clone() };
        assert_eq!(opened_margin(&market, PerpetualMarginType::Cross), PerpetualMarginType::Cross, "the margin type the user chose in Settings");
        assert_eq!(opened_margin(&isolated_only, PerpetualMarginType::Cross), PerpetualMarginType::Isolated, "a market that only allows isolated stays isolated");

        let increase = position_action(&market, &asset, Some(held.clone()), GemPerpetualPositionKind::Increase, PerpetualMarginType::Isolated).unwrap();
        let GemPerpetualPositionAction::Increase { data } = &increase else { panic!("expected an increase") };
        assert_eq!(data.margin_type, PerpetualMarginType::Cross, "a position opened cross stays cross");

        let reduce = position_action(&market, &asset, Some(held.clone()), GemPerpetualPositionKind::Reduce, PerpetualMarginType::Isolated).unwrap();
        let GemPerpetualPositionAction::Reduce { data, position } = &reduce else { panic!("expected a reduce") };
        assert_eq!(
            (&data.direction, data.leverage, &data.margin_type),
            (&PerpetualDirection::Short, 5, &PerpetualMarginType::Cross),
            "a reduce keeps the position direction"
        );
        assert_eq!(*position, held);
        assert_eq!(
            perpetual_amount_type(&reduce, held.leverage),
            GemAmountType::Perpetual {
                position: GemAmountPerpetualPosition::Reduce {
                    available: 2_500_000u64.into(),
                    minimum: reduce_minimum_value(&held, market.price, asset.decimals),
                },
                direction: PerpetualDirection::Short,
                price: market.price,
                leverage: 5,
                size_decimals: asset.decimals,
            }
        );
        let encoded = serde_json::to_string(&reduce).unwrap();
        assert_eq!(serde_json::from_str::<GemPerpetualPositionAction>(&encoded).unwrap(), reduce, "the action survives a route round trip");

        assert!(
            position_action(&market, &asset, None, GemPerpetualPositionKind::Increase, PerpetualMarginType::Isolated).is_err(),
            "increasing needs a position"
        );
        let unindexed = Perpetual {
            identifier: "BTC".to_string(),
            ..Perpetual::mock()
        };
        assert!(position_action(&unindexed, &asset, None, open_long, PerpetualMarginType::Isolated).is_err());
    }

    #[test]
    fn test_full_reduce_uses_the_exact_close_transfer() {
        let market = Perpetual { price: 3390.0, ..Perpetual::mock() };
        let asset = Asset {
            decimals: 4,
            ..Asset::from_chain(Chain::HyperCore)
        };
        let close_data = |transfer: &GemTransferData| match transfer.input_type.get_perpetual_type().unwrap() {
            PerpetualType::Close { data } => Some(data.clone()),
            _ => None,
        };
        for direction in [PerpetualDirection::Long, PerpetualDirection::Short] {
            for margin_type in [PerpetualMarginType::Cross, PerpetualMarginType::Isolated] {
                for leverage in [1, 5] {
                    let held = PerpetualPosition {
                        direction: direction.clone(),
                        margin_type: margin_type.clone(),
                        size: 0.002,
                        size_value: 6.78,
                        leverage,
                        margin_amount: 6.0 / f64::from(leverage),
                        entry_price: 3000.0,
                        pnl: 0.78,
                        ..PerpetualPosition::mock()
                    };
                    let action = position_action(&market, &asset, Some(held.clone()), GemPerpetualPositionKind::Reduce, PerpetualMarginType::Isolated).unwrap();
                    let close = close_transfer(&market, &asset, Some(held)).unwrap();
                    for use_max_amount in [false, true] {
                        let reduce = order_transfer(action.clone(), BigInt::from(6_000_000 / u64::from(leverage)), use_max_amount, leverage, None, None);
                        assert_eq!(
                            (close_data(&reduce), &reduce.recipient, &reduce.value, reduce.use_max_amount),
                            (close_data(&close), &close.recipient, &close.value, close.use_max_amount)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn test_partial_reduce_keeps_the_requested_size_even_with_the_max_flag() {
        let market = Perpetual { price: 3390.0, ..Perpetual::mock() };
        let asset = Asset {
            decimals: 4,
            ..Asset::from_chain(Chain::HyperCore)
        };
        for (direction, price) in [(PerpetualDirection::Long, "3322.2"), (PerpetualDirection::Short, "3457.8")] {
            let held = PerpetualPosition {
                direction: direction.clone(),
                size: 0.0118,
                margin_amount: 40.0,
                ..PerpetualPosition::mock()
            };
            let action = position_action(&market, &asset, Some(held), GemPerpetualPositionKind::Reduce, PerpetualMarginType::Isolated).unwrap();
            for use_max_amount in [false, true] {
                let transfer = order_transfer(action.clone(), 12_000_000.into(), use_max_amount, 1, None, None);
                let reduced = match transfer.input_type.get_perpetual_type().unwrap() {
                    PerpetualType::Reduce { data } => Some((data.data.size.as_str(), data.data.price.as_str(), &data.position_direction)),
                    _ => None,
                };
                assert_eq!(reduced, Some(("0.0035", price, &direction)));
                assert_eq!(transfer.value, 12_000_000.into());
            }
        }
    }

    #[test]
    fn test_partial_reduce_closes_the_typed_share_of_the_position() {
        let asset = Asset {
            decimals: 4,
            ..Asset::from_chain(Chain::HyperCore)
        };
        for (margin_type, price, margin_amount, half) in [
            (PerpetualMarginType::Isolated, 105.0, 15.0, 7_500_000u64),
            (PerpetualMarginType::Isolated, 95.0, 5.0, 2_500_000),
            (PerpetualMarginType::Cross, 105.0, 10.5, 5_250_000),
        ] {
            let market = Perpetual { price, ..Perpetual::mock() };
            let held = PerpetualPosition {
                margin_type,
                size: 1.0,
                leverage: 10,
                entry_price: 100.0,
                margin_amount,
                ..PerpetualPosition::mock()
            };
            let action = position_action(&market, &asset, Some(held), GemPerpetualPositionKind::Reduce, PerpetualMarginType::Isolated).unwrap();
            let reduced = |usdc_value: BigInt| match order_transfer(action.clone(), usdc_value, false, 10, None, None).input_type.get_perpetual_type().unwrap() {
                PerpetualType::Reduce { data } => data.data.clone(),
                perpetual_type => panic!("expected a reduce, got {perpetual_type:?}"),
            };
            let data = reduced(half.into());
            assert_eq!(
                (data.size.as_str(), data.margin_amount, data.fiat_value),
                ("0.5", margin_amount / 2.0, price / 2.0),
                "half of the shown margin reduces half of the position, the isolated margin carrying the unrealized pnl"
            );
            let GemAmountType::Perpetual {
                position: GemAmountPerpetualPosition::Reduce { minimum, .. },
                ..
            } = perpetual_amount_type(&action, 10)
            else {
                panic!("expected a reduce amount")
            };
            assert!(reduced(minimum.into()).fiat_value >= 10.0, "the smallest amount the screen accepts still makes a $10 order");
        }
    }

    #[test]
    fn test_order_transfer_and_close_transfer_address_the_provider() {
        let market = Perpetual::mock();
        let asset = Asset::from_chain(Chain::HyperCore);
        let open = position_action(&market, &asset, None, GemPerpetualPositionKind::Open { direction: PerpetualDirection::Long }, PerpetualMarginType::Isolated).unwrap();
        let transfer = order_transfer(open, BigInt::from(50_000_000), false, 8, Some(120.5), None);
        let TransactionInputType::Perpetual {
            perpetual_type: PerpetualType::Open { data },
            ..
        } = &transfer.input_type
        else {
            panic!("expected an open perpetual transfer")
        };
        let formatted = GemPerpetual::new(PerpetualProvider::Hypercore).format_price(120.5, asset.decimals);
        assert_eq!(
            (data.leverage, data.take_profit.as_deref()),
            (8, Some(formatted.as_str())),
            "the chosen leverage and a formatted trigger price go into the order"
        );
        assert_eq!(transfer.value, BigInt::from(50_000_000));
        assert_eq!(transfer.recipient, GemPerpetual::new(PerpetualProvider::Hypercore).recipient());

        let close = close_transfer(&market, &asset, Some(PerpetualPosition::mock())).unwrap();
        assert!(matches!(
            close.input_type,
            TransactionInputType::Perpetual {
                perpetual_type: PerpetualType::Close { .. },
                ..
            }
        ));
        assert!(close_transfer(&market, &asset, None).is_err());
    }

    #[test]
    fn test_every_perpetual_transfer_carries_the_chain_collateral_as_its_base_asset() {
        let market = Perpetual::mock();
        let asset = Asset::from_chain(Chain::HyperCore);
        let chain_collateral = collateral_asset_id(Chain::HyperCore).unwrap();
        let open = position_action(&market, &asset, None, GemPerpetualPositionKind::Open { direction: PerpetualDirection::Long }, PerpetualMarginType::Isolated).unwrap();
        let transfers = [order_transfer(open, BigInt::from(50_000_000), false, 8, None, None), close_transfer(&market, &asset, Some(PerpetualPosition::mock())).unwrap()];

        for transfer in transfers {
            assert_eq!(
                transfer.input_type.get_perpetual_type().unwrap().base_asset().id,
                chain_collateral,
                "the collateral a transfer carries and the one the chain answers for must stay the same asset: the confirm load reads the balance row of the first and the price of the second"
            );
        }
    }

    #[test]
    fn test_hypercore_collateral_is_priced_at_one_dollar() {
        let price = collateral_price(Chain::HyperCore).unwrap();

        assert_eq!(price.asset_id.chain, Chain::HyperCore);
        assert_eq!(price.price, 1.0);
    }

    #[test]
    fn test_changed_perpetual_prices() {
        let rising = Perpetual {
            name: "BTC".to_string(),
            price: 110.0,
            price_percent_change_24h: 10.0,
            ..Perpetual::mock()
        };
        let falling = Perpetual {
            name: "ETH".to_string(),
            price: 90.0,
            price_percent_change_24h: -10.0,
            ..Perpetual::mock()
        };
        let unchanged = Perpetual {
            name: "SOL".to_string(),
            price: 20.0,
            ..Perpetual::mock()
        };
        let prices = HashMap::from([("BTC".to_string(), 150.0), ("ETH".to_string(), 75.0), ("SOL".to_string(), 20.0), ("DOGE".to_string(), 1.0)]);

        assert_eq!(
            changed_perpetual_prices(prices, &[rising, falling, unchanged]),
            vec![
                PerpetualPrice {
                    coin: "BTC".to_string(),
                    price: 150.0,
                    price_percent_change_24h: 50.0,
                },
                PerpetualPrice {
                    coin: "ETH".to_string(),
                    price: 75.0,
                    price_percent_change_24h: -25.0,
                },
            ],
            "the 24h change moves with the live price, measured from the same previous-day price of 100"
        );
    }

    #[test]
    fn test_balance_update_targets_perpetual_usdc() {
        let update = balance_update(&PerpetualBalance {
            available: 1234.5,
            reserved: 0.25,
            withdrawable: 1000.0,
        })
        .unwrap();
        assert_eq!(update.asset_id, HYPERCORE_PERPETUAL_USDC.id);
        match update.update_type {
            GemBalanceUpdateType::Perpetual { available, reserved, withdrawable } => {
                assert_eq!(available, BigUint::from(1_234_500_000u64));
                assert_eq!(reserved, BigUint::from(250_000u32));
                assert_eq!(withdrawable, BigUint::from(1_000_000_000u64));
            }
            update_type => panic!("expected a perpetual update, got {update_type:?}"),
        }
    }

    #[test]
    fn test_show_perpetuals_needs_flag_multicoin_and_hyperliquid_chain() {
        assert!(show_perpetuals(true, WalletType::Multicoin, &[Chain::Arbitrum]));
        assert!(!show_perpetuals(false, WalletType::Multicoin, &[Chain::Arbitrum]));
        assert!(!show_perpetuals(true, WalletType::Single, &[Chain::Arbitrum]));
        assert!(!show_perpetuals(true, WalletType::Multicoin, &[Chain::Bitcoin]));
    }

    #[test]
    fn test_funding_apr_annualizes_the_hourly_rate() {
        assert_eq!(funding_apr(0.0001), 0.0001 * 8760.0);
        assert_eq!(funding_apr(0.0), 0.0);
    }

    #[test]
    fn test_slippage_price_moves_against_the_trader() {
        assert_eq!(slippage_price(100.0, PerpetualDirection::Long, true, 2.0), 102.0);
        assert_eq!(slippage_price(100.0, PerpetualDirection::Short, true, 2.0), 98.0);
        assert_eq!(slippage_price(100.0, PerpetualDirection::Long, false, 2.0), 98.0);
        assert_eq!(slippage_price(100.0, PerpetualDirection::Short, false, 2.0), 102.0);
    }

    #[test]
    fn test_order_amounts_scale_the_margin_by_leverage() {
        let (size, fiat_value, margin) = order_amounts(50.0, 4, 200.0);

        assert_eq!(size, 1.0);
        assert_eq!(fiat_value, 200.0);
        assert_eq!(margin, 50.0);
    }

    #[test]
    fn test_only_reduce_closes_a_position() {
        assert!(GemPerpetualOrderAction::Open.opens_position());
        assert!(GemPerpetualOrderAction::Increase.opens_position());
        assert!(!GemPerpetualOrderAction::Reduce { position: PerpetualPosition::mock() }.opens_position());
    }

    #[test]
    fn test_slippage_percent_defaults_to_two() {
        assert_eq!(slippage_percent(None), 2.0);
        assert_eq!(slippage_percent(Some(0.5)), 0.5);
    }

    #[test]
    fn test_confirm_details_read_the_reduce_direction_from_the_position_and_leave_a_modify_without_details() {
        let data = PerpetualConfirmData::mock(PerpetualDirection::Long, 0, None, None);
        let reduce = confirm_details(
            &Asset::mock_perpetual(),
            &PerpetualType::Reduce {
                data: PerpetualReduceData {
                    data: data.clone(),
                    position_direction: PerpetualDirection::Short,
                },
            },
        )
        .unwrap();
        assert_eq!(
            reduce.summary,
            GemPerpetualConfirmDetailsSummary {
                text: Some(GemLocalizedText::PositionChange {
                    change: GemPositionChange::Reduce,
                    direction: PerpetualDirection::Short,
                }),
                tone: GemValueTone::Neutral,
            }
        );

        let open = confirm_details(&Asset::mock_perpetual(), &PerpetualType::Open { data }).unwrap();
        assert_eq!(
            open.summary,
            GemPerpetualConfirmDetailsSummary {
                text: Some(GemLocalizedText::Position {
                    direction: PerpetualDirection::Long,
                    leverage: GemFormattedNumber::leverage(5.0),
                }),
                tone: GemValueTone::Positive,
            }
        );

        assert!(
            confirm_details(
                &Asset::mock_perpetual(),
                &PerpetualType::Modify {
                    data: PerpetualModifyConfirmData::mock(vec![], None, None)
                }
            )
            .is_none()
        );
    }

    #[test]
    fn test_confirm_details_sections_carry_finished_rows_and_the_trigger_prices_the_provider_sent() {
        let data = PerpetualConfirmData {
            closing: Some(PerpetualClosingPosition {
                pnl: 5.0,
                entry_price: 100.0,
                initial_margin: 50.0,
            }),
            margin_amount: 62.5,
            ..PerpetualConfirmData::mock(PerpetualDirection::Long, 0, Some("12.345".to_string()), None)
        };
        let sections = confirm_details(&Asset::mock_perpetual(), &PerpetualType::Close { data }).unwrap().sections;
        let rows = |index: usize| sections[index].rows();

        assert_eq!(
            rows(0),
            vec![
                GemListRow::Label {
                    title: GemListRowTitle::Position,
                    text: GemLocalizedText::Position {
                        direction: PerpetualDirection::Long,
                        leverage: GemFormattedNumber::leverage(5.0),
                    },
                    tone: GemValueTone::Positive,
                    info: None,
                    progress: false,
                },
                GemListRow::Label {
                    title: GemListRowTitle::Pnl,
                    text: GemLocalizedText::Pnl {
                        amount: GemFormattedNumber::signed_usd(5.0),
                        percent: GemFormattedNumber::percentage(10.0, GemPercentageStyle::Signed),
                    },
                    tone: GemValueTone::Positive,
                    info: None,
                    progress: false,
                },
            ]
        );
        assert_eq!(
            rows(2),
            vec![GemListRow::Lines {
                title: GemListRowTitle::AutoClose,
                lines: vec![GemLocalizedText::TriggerOrder {
                    order: GemTriggerOrder::TakeProfit,
                    price: Some(GemFormattedNumber::usd(12.345).with_places(3)),
                }],
                info: None,
            }],
            "a machine decimal price is parsed once in Core, never by a locale-aware app parser"
        );
        assert_eq!(
            rows(3).first(),
            Some(&GemListRow::Amount {
                title: GemListRowTitle::MarketPrice,
                amount: GemFormattedNumber::usd(123.45).with_places(2),
                info: None,
            })
        );
    }

    #[test]
    fn test_the_amount_autoclose_row_names_each_trigger_and_falls_back_to_a_dash() {
        let lines = |row: GemListRow| match row {
            GemListRow::Lines { lines, .. } => lines,
            row => panic!("expected lines, got {row:?}"),
        };

        assert_eq!(
            lines(amount_autoclose_row(&Asset::mock_perpetual(), Some(12.345), Some(9.0))),
            vec![
                GemLocalizedText::TriggerOrder {
                    order: GemTriggerOrder::TakeProfit,
                    price: Some(GemFormattedNumber::usd(12.345).with_places(3)),
                },
                GemLocalizedText::TriggerOrder {
                    order: GemTriggerOrder::StopLoss,
                    price: Some(GemFormattedNumber::usd(9.0).with_places(4)),
                },
            ]
        );
        assert_eq!(
            lines(amount_autoclose_row(&Asset::mock_perpetual(), None, Some(9.0))),
            vec![GemLocalizedText::TriggerOrder {
                order: GemTriggerOrder::StopLoss,
                price: Some(GemFormattedNumber::usd(9.0).with_places(4)),
            }],
            "a stop loss on its own is still named"
        );
        assert_eq!(lines(amount_autoclose_row(&Asset::mock_perpetual(), None, None)), vec![GemLocalizedText::Text { text: EMPTY_VALUE.to_string() }]);
        assert_eq!(
            amount_autoclose_row(&Asset::mock_perpetual(), None, None),
            GemListRow::Lines {
                title: GemListRowTitle::AutoClose,
                lines: vec![GemLocalizedText::Text { text: EMPTY_VALUE.to_string() }],
                info: Some(GemInfoTopic::AutoClose),
            }
        );
    }

    #[test]
    fn test_confirm_details_leave_out_the_rows_the_data_has_no_value_for() {
        let sections = confirm_details(
            &Asset::mock_perpetual(),
            &PerpetualType::Open {
                data: PerpetualConfirmData::mock(PerpetualDirection::Short, 0, None, None),
            },
        )
        .unwrap()
        .sections;

        assert_eq!(sections.len(), 3, "no pnl row, and no autoclose section without a trigger order");
        assert_eq!(sections[0].rows().len(), 1);
        assert_eq!(sections[2].rows().len(), 2, "no entry price row");
    }

    #[test]
    fn test_perpetual_order_keeps_the_position_action_and_prices_in_the_slippage() {
        let open = order(PerpetualProvider::Hypercore, GemPerpetualOrderInput::mock(GemPerpetualOrderAction::Open));
        let increase = order(PerpetualProvider::Hypercore, GemPerpetualOrderInput::mock(GemPerpetualOrderAction::Increase));
        let reduce = order(
            PerpetualProvider::Hypercore,
            GemPerpetualOrderInput::mock(GemPerpetualOrderAction::Reduce {
                position: PerpetualPosition {
                    direction: PerpetualDirection::Short,
                    ..PerpetualPosition::mock()
                },
            }),
        );

        let PerpetualType::Open { data } = open else { panic!("expected an open order") };
        assert_eq!(data.slippage, 2.0);
        assert_eq!(data.market_price, 100.0);
        assert_eq!(data.fiat_value, 200.0);
        assert_eq!(data.margin_amount, 50.0);
        assert!(matches!(increase, PerpetualType::Increase { .. }));
        let PerpetualType::Reduce { data: reduce } = reduce else { panic!("expected a reduce order") };
        assert_eq!(reduce.position_direction, PerpetualDirection::Short);
    }

    #[test]
    fn test_perpetual_close_order_carries_the_position_result() {
        let data = close_order(
            PerpetualProvider::Hypercore,
            GemPerpetualCloseInput {
                asset_index: 1,
                direction: PerpetualDirection::Long,
                margin_type: PerpetualMarginType::Cross,
                base_asset: Asset::mock(),
                asset: Asset::mock(),
                market_price: 100.0,
                size: -2.0,
                leverage: 4,
                pnl: 12.5,
                entry_price: 90.0,
                margin_amount: 50.0,
                slippage: None,
            },
        );

        assert_eq!(
            data.closing,
            Some(PerpetualClosingPosition {
                pnl: 12.5,
                entry_price: 90.0,
                initial_margin: 45.0,
            }),
            "the margin the position opened with, not the margin in use"
        );
        assert_eq!(data.fiat_value, 200.0);
    }

    #[test]
    fn test_merge_candle() {
        let candles = vec![ChartCandleStick::mock(1000, 100.0), ChartCandleStick::mock(2000, 100.0)];

        let replaced = merge_candle(&candles, ChartCandleStick::mock(2000, 105.0));
        assert_eq!(replaced.len(), 2);
        assert_eq!(replaced[0].date, candles[0].date);
        assert_eq!(replaced[1].close, 105.0);

        let appended = merge_candle(&candles, ChartCandleStick::mock(3000, 110.0));
        assert_eq!(appended.len(), 2);
        assert_eq!(appended[0].date, candles[1].date);
        assert_eq!(appended[1].close, 110.0);

        assert_eq!(merge_candle(&candles, ChartCandleStick::mock(500, 90.0)), candles);
        assert_eq!(merge_candle(&[], ChartCandleStick::mock(500, 90.0)), Vec::new());

        let coin = symbol(&Perpetual::mock());
        let update = ChartCandleUpdate {
            coin: coin.clone(),
            interval: "30m".to_string(),
            candle: ChartCandleStick::mock(3000, 110.0),
        };
        assert_eq!(merged_candles(&candles, update.clone(), &coin, &ChartPeriod::Day), Some(appended));
        assert_eq!(
            merged_candles(
                &candles,
                ChartCandleUpdate {
                    interval: "1m".to_string(),
                    ..update.clone()
                },
                &coin,
                &ChartPeriod::Day
            ),
            None,
            "a candle for another interval is not this chart's"
        );
        assert_eq!(merged_candles(&candles, ChartCandleUpdate { coin: "OTHER".to_string(), ..update.clone() }, &coin, &ChartPeriod::Day), None);
        assert_eq!(merged_candles(&[], update, &coin, &ChartPeriod::Day), None, "a streamed candle before the first load is not an empty chart");
    }

    #[test]
    fn test_candle_interval() {
        assert_eq!(candle_interval(&ChartPeriod::Hour), "1m");
        assert_eq!(candle_interval(&ChartPeriod::Day), "30m");
        assert_eq!(candle_interval(&ChartPeriod::Week), "4h");
        assert_eq!(candle_interval(&ChartPeriod::Month), "12h");
        assert_eq!(candle_interval(&ChartPeriod::Year), "1w");
        assert_eq!(candle_interval(&ChartPeriod::All), "1M");
    }

    #[test]
    fn test_the_market_screen_lists_its_sections_in_order() {
        let counts = GemPerpetualMarketCounts {
            positions: 1,
            pinned: 1,
            markets: 2,
            recents: 1,
        };

        assert_eq!(
            market_view(&counts, false, true).sections,
            vec![GemPerpetualMarketSection::Header, GemPerpetualMarketSection::Positions, GemPerpetualMarketSection::Pinned, GemPerpetualMarketSection::Markets]
        );
        assert_eq!(
            market_view(&counts, true, true).sections,
            vec![GemPerpetualMarketSection::Recents, GemPerpetualMarketSection::Positions, GemPerpetualMarketSection::Pinned, GemPerpetualMarketSection::Markets],
            "an empty search query offers the recents above the rest"
        );
        let nothing = market_view(
            &GemPerpetualMarketCounts {
                positions: 0,
                pinned: 0,
                markets: 0,
                recents: 0,
            },
            true,
            false,
        );
        assert!(nothing.sections.is_empty());
        assert!(matches!(nothing.phase, GemListPhase::Empty { .. }));
    }

    #[test]
    fn test_the_balance_header_totals_the_collateral_and_offers_a_withdrawal_only_with_something_to_withdraw() {
        let header = balance_header(
            Some(PerpetualBalance {
                available: 50.0,
                reserved: 25.0,
                withdrawable: 50.0,
            }),
            WalletType::Multicoin,
            true,
        );

        let enabled = |header: GemValueHeader| match header.actions {
            Some(GemHeaderActions::Buttons { buttons }) => buttons.into_iter().map(|button| (button.kind, button.is_enabled)).collect(),
            Some(GemHeaderActions::WatchOnly) | None => vec![],
        };
        assert_eq!(header.title, GemLocalizedText::Number { number: GemFormattedNumber::usd(75.0) });
        assert_eq!(header.subtitle, Some(GemRowText::neutral(GemLocalizedText::AvailableBalance { amount: GemFormattedNumber::usd(50.0) })));
        assert_eq!(enabled(header), vec![(GemHeaderButtonKind::Withdraw, true), (GemHeaderButtonKind::Deposit, true)]);

        let empty = balance_header(None, WalletType::Multicoin, true);
        assert_eq!(empty.title, GemLocalizedText::Number { number: GemFormattedNumber::usd(0.0) });
        assert_eq!(enabled(empty), vec![(GemHeaderButtonKind::Withdraw, false), (GemHeaderButtonKind::Deposit, true)], "an empty balance has nothing to withdraw");
        assert_eq!(balance_header(None, WalletType::View, true).actions, Some(GemHeaderActions::WatchOnly));

        let withdraw = |balance: PerpetualBalance| {
            enabled(balance_header(Some(balance), WalletType::Multicoin, true))
                .into_iter()
                .find(|(kind, _)| *kind == GemHeaderButtonKind::Withdraw)
                .map(|(_, is_enabled)| is_enabled)
        };
        let leveraged = PerpetualBalance {
            available: 50.0,
            reserved: 50.0,
            withdrawable: 0.0,
        };
        let underwater = PerpetualBalance {
            available: 0.0,
            reserved: 706.0,
            withdrawable: 305.0,
        };
        assert_eq!(withdraw(leveraged.clone()), Some(false), "margin left over above 10x leverage is not withdrawable");
        assert_eq!(withdraw(underwater.clone()), Some(true), "hyperliquid still pays out below the initial margin");
        assert_eq!(balance_total(Some(&leveraged)), GemFormattedNumber::usd(100.0));
        assert_eq!(balance_total(Some(&underwater)), GemFormattedNumber::usd(706.0));
        assert_eq!(balance_total(None), GemFormattedNumber::usd(0.0));
    }

    #[test]
    fn test_perpetual_address() {
        for chain in [Chain::Arbitrum, Chain::HyperCore, Chain::Hyperliquid] {
            assert_eq!(perpetual_address(&[Account::mock(Chain::Bitcoin, "bc1"), Account::mock(chain, "0xhl")]), Some("0xhl".to_string()), "{chain:?}");
        }
        assert_eq!(perpetual_address(&[Account::mock(Chain::Bitcoin, "bc1"), Account::mock(Chain::Ethereum, "0xeth")]), None);
    }
}
