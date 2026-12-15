use std::iter::Sum;

use model_derive::Model;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumString};

use crate::{Asset, AssetId, DateTime, PerpetualId, PerpetualMarginType, PerpetualPosition, PerpetualProvider};

#[derive(Debug, Clone, PartialEq)]
pub struct PerpetualAddress {
    pub provider: PerpetualProvider,
    pub address: String,
    pub referred_at: DateTime,
    pub cumulative_volume_usd: f64,
    pub cumulative_referral_earned_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(rename_all = "camelCase")]
pub struct Perpetual {
    pub id: PerpetualId,
    pub name: String,
    pub provider: PerpetualProvider,
    pub asset_id: AssetId,
    pub identifier: String,
    pub price: f64,
    pub price_percent_change_24h: f64,
    pub open_interest: f64,
    pub volume_24h: f64,
    pub funding: f64,
    pub max_leverage: u8,
    pub is_isolated_only: bool,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PerpetualMarketData {
    pub coin: String,
    pub price: f64,
    pub price_percent_change_24h: f64,
    pub open_interest: f64,
    pub volume_24h: f64,
    pub funding: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(rename_all = "camelCase")]
pub struct PerpetualPrice {
    pub coin: String,
    pub price: f64,
    pub price_percent_change_24h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(rename_all = "camelCase")]
pub struct PerpetualBasic {
    pub asset_id: AssetId,
    pub perpetual_id: PerpetualId,
    pub provider: PerpetualProvider,
}

#[derive(Debug, Clone, Serialize, Deserialize, Model)]
#[model(swift = "Sendable")]
pub struct PerpetualSearchData {
    pub perpetual: Perpetual,
    pub asset: Asset,
}

impl Perpetual {
    pub fn as_basic(&self) -> PerpetualBasic {
        PerpetualBasic {
            asset_id: self.asset_id.clone(),
            perpetual_id: self.id.clone(),
            provider: self.provider.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, AsRefStr, EnumString, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum PerpetualDirection {
    Short,
    Long,
}

#[derive(Debug, Clone, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
pub struct PerpetualPositionData {
    pub perpetual: Perpetual,
    pub asset: Asset,
    pub position: PerpetualPosition,
}

#[derive(Debug, Clone, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
pub struct PerpetualData {
    pub perpetual: Perpetual,
    pub asset: Asset,
    pub metadata: PerpetualMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerpetualPositionsSummary {
    pub positions: Vec<PerpetualPosition>,
    pub balance: PerpetualBalance,
}

#[derive(Debug, Clone)]
pub struct PerpetualAccountPositions {
    pub mode: PerpetualAccountMode,
    pub summary: PerpetualPositionsSummary,
    pub is_complete: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
pub struct PerpetualBalance {
    pub available: f64,
    pub reserved: f64,
    pub withdrawable: f64,
}

impl Sum for PerpetualBalance {
    fn sum<I: Iterator<Item = Self>>(balances: I) -> Self {
        balances.fold(
            Self {
                available: 0.0,
                reserved: 0.0,
                withdrawable: 0.0,
            },
            |total, balance| Self {
                available: total.available + balance.available,
                reserved: total.reserved + balance.reserved,
                withdrawable: total.withdrawable + balance.withdrawable,
            },
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, AsRefStr, EnumString, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
pub enum PerpetualAccountMode {
    Standard,
    Unified,
}

#[derive(Debug, Clone, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(rename_all = "camelCase")]
pub struct PerpetualMetadata {
    pub is_pinned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PerpetualConfirmData {
    pub direction: PerpetualDirection,
    pub margin_type: PerpetualMarginType,
    pub base_asset: Asset,
    pub asset_index: i32,
    pub price: String,
    pub fiat_value: f64,
    pub size: String,
    pub slippage: f64,
    pub leverage: u8,
    pub closing: Option<PerpetualClosingPosition>,
    pub market_price: f64,
    pub margin_amount: f64,
    pub take_profit: Option<String>,
    pub stop_loss: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PerpetualClosingPosition {
    pub pnl: f64,
    pub entry_price: f64,
    pub initial_margin: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccountDataType {
    Activate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CancelOrderData {
    pub asset_index: i32,
    pub order_id: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TPSLOrderData {
    pub direction: PerpetualDirection,
    pub take_profit: Option<String>,
    pub stop_loss: Option<String>,
    pub size: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PerpetualModifyPositionType {
    Tpsl { order: TPSLOrderData },
    Cancel { orders: Vec<CancelOrderData> },
    Leverage { leverage: u8, margin_type: PerpetualMarginType },
}

#[derive(Debug, Clone)]
pub struct PerpetualModifyConfirmData {
    pub base_asset: Asset,
    pub asset_index: i32,
    pub modify_types: Vec<PerpetualModifyPositionType>,
    pub take_profit_order_id: Option<u64>,
    pub stop_loss_order_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct PerpetualReduceData {
    pub data: PerpetualConfirmData,
    pub position_direction: PerpetualDirection,
}

#[derive(Debug, Clone)]
pub enum PerpetualType {
    Open { data: PerpetualConfirmData },
    Close { data: PerpetualConfirmData },
    Modify { data: PerpetualModifyConfirmData },
    Increase { data: PerpetualConfirmData },
    Reduce { data: PerpetualReduceData },
}

impl PerpetualType {
    pub fn fiat_value(&self) -> Option<f64> {
        match self {
            Self::Open { data } | Self::Close { data } | Self::Increase { data } => Some(data.fiat_value),
            Self::Reduce { data } => Some(data.data.fiat_value),
            Self::Modify { .. } => None,
        }
    }

    pub fn base_asset(&self) -> &Asset {
        match self {
            Self::Open { data } | Self::Close { data } | Self::Increase { data } => &data.base_asset,
            Self::Modify { data } => &data.base_asset,
            Self::Reduce { data } => &data.data.base_asset,
        }
    }

    pub fn adds_exposure(&self) -> bool {
        match self {
            Self::Open { .. } | Self::Increase { .. } => true,
            Self::Close { .. } | Self::Reduce { .. } | Self::Modify { .. } => false,
        }
    }
}
