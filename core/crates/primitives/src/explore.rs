use serde::{Deserialize, Serialize};

use crate::{AssetBasic, AssetId, AssetPriceInfo};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreResponse {
    pub sections: Vec<ExploreSection>,
    pub assets: Vec<AssetBasic>,
    pub prices: Vec<AssetPriceInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ExploreSection {
    Markets(ExploreMarkets),
    Assets(ExploreAssets),
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreMarkets {
    pub market_cap: f64,
    pub market_cap_change_percentage_24h: f64,
    pub total_volume_24h: f64,
    pub total_volume_change_percentage_24h: f64,
    pub fear_greed_index: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreAssets {
    pub list: ExploreAssetList,
    pub layout: ExploreLayout,
    pub asset_ids: Vec<AssetId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExploreAssetList {
    Trending,
    Gainers,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExploreLayout {
    Cards,
    Rows,
    #[serde(other)]
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_a_section_or_value_the_app_does_not_know_decodes_as_unknown() {
        let json = r#"[
            {"type": "assets", "list": "trending", "layout": "cards", "assetIds": ["bitcoin"]},
            {"type": "news", "items": []},
            {"type": "assets", "list": "recentlyViewed", "layout": "carousel", "assetIds": []}
        ]"#;

        let sections: Vec<ExploreSection> = serde_json::from_str(json).unwrap();

        assert_eq!(
            sections,
            vec![
                ExploreSection::Assets(ExploreAssets {
                    list: ExploreAssetList::Trending,
                    layout: ExploreLayout::Cards,
                    asset_ids: vec![AssetId::from_chain(crate::Chain::Bitcoin)],
                }),
                ExploreSection::Unknown,
                ExploreSection::Assets(ExploreAssets {
                    list: ExploreAssetList::Unknown,
                    layout: ExploreLayout::Unknown,
                    asset_ids: vec![],
                }),
            ]
        );
    }
}
