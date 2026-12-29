use primitives::{AssetId, ChartDateValue, ChartValuePercentage};

use crate::services::assets::model::GemAssetItemRow;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemPortfolioAsset {
    pub asset_id: AssetId,
    pub row: GemAssetItemRow,
    pub is_selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GemPortfolioValues {
    pub values: Vec<ChartDateValue>,
    pub pnl_values: Vec<ChartDateValue>,
    pub all_time_high: Option<ChartValuePercentage>,
    pub all_time_low: Option<ChartValuePercentage>,
}
