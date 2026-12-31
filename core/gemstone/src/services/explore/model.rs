use primitives::{Asset, AssetList, MarketMetric};

use crate::formatted_number::GemFormattedNumber;
use crate::models::state::{GemLoad, GemLoadState};
use crate::services::assets::model::{GemAssetItemRow, GemSearchListRow};
use crate::services::search::GemSearchScope;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemExplore {
    pub state: GemLoadState,
    pub sections: Vec<GemExploreSection>,
}

impl GemExplore {
    pub(super) fn load(&self) -> GemLoad<Vec<GemExploreSection>> {
        GemLoad {
            state: self.state.clone(),
            value: self.sections.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemExploreSection {
    Markets {
        stats: Vec<GemExploreStat>,
    },
    Assets {
        list: GemExploreList,
        layout: GemExploreLayout,
        scope: GemSearchScope,
        items: Vec<GemExploreAssetItem>,
    },
    Lists {
        lists: Vec<AssetList>,
        rows: Vec<GemSearchListRow>,
        has_more: bool,
    },
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemExploreStat {
    pub metric: MarketMetric,
    pub content: GemExploreStatContent,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemExploreStatContent {
    Value { value: GemFormattedNumber, change: GemFormattedNumber },
    Gauge { index: GemFormattedNumber, progress: f64 },
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum GemExploreList {
    Trending,
    Gainers,
    Losers,
    Popular,
    MarketCap,
    Named { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemExploreLayout {
    Cards,
    Rows,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemExploreAssetItem {
    pub asset: Asset,
    pub row: GemAssetItemRow,
}
