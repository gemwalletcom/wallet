use model_derive::Model;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumString};

use crate::{AssetId, ChartPeriod};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, AsRefStr, EnumString, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
pub enum MarketMetric {
    MarketCap,
    Volume,
    FearGreed,
}

impl MarketMetric {
    pub fn chart_periods(&self) -> Vec<ChartPeriod> {
        match self {
            Self::MarketCap | Self::Volume => vec![ChartPeriod::Day, ChartPeriod::Week, ChartPeriod::Month, ChartPeriod::Year],
            Self::FearGreed => vec![ChartPeriod::Week, ChartPeriod::Month, ChartPeriod::Year],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Markets {
    pub market_cap: f64,
    pub market_cap_change_percentage_24h: f64,

    pub assets: MarketsAssets,
    pub dominance: Vec<MarketDominance>,

    pub total_volume_24h: f64,
    pub total_volume_change_percentage_24h: f64,
    pub fear_greed_index: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketsAssets {
    pub trending: Vec<AssetId>,
    pub gainers: Vec<AssetId>,
    pub losers: Vec<AssetId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketDominance {
    pub asset_id: String,
    pub dominance: f64,
}
