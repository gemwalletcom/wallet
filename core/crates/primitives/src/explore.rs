use serde::{Deserialize, Serialize};

use crate::{AssetBasic, AssetList};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreResponse {
    pub sections: Vec<ExploreSection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ExploreSection {
    Markets(ExploreMarkets),
    Assets(ExploreAssets),
    Lists(ExploreLists),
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
    pub id: String,
    pub name: String,
    pub layout: ExploreLayout,
    pub assets: Vec<ExploreAsset>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreLists {
    pub lists: Vec<AssetList>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreAsset {
    pub asset: AssetBasic,
    pub market_cap: Option<f64>,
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
            {"type": "assets", "id": "trending", "name": "Trending", "layout": "cards", "assets": []},
            {"type": "lists", "lists": [{"id": "stablecoins", "name": "Stablecoins", "count": 12}]},
            {"type": "news", "items": []},
            {"type": "assets", "id": "xstocks", "name": "xStocks", "layout": "carousel", "assets": []}
        ]"#;

        let sections: Vec<ExploreSection> = serde_json::from_str(json).unwrap();

        assert_eq!(
            sections,
            vec![
                ExploreSection::Assets(ExploreAssets {
                    id: "trending".to_string(),
                    name: "Trending".to_string(),
                    layout: ExploreLayout::Cards,
                    assets: vec![],
                }),
                ExploreSection::Lists(ExploreLists { lists: vec![AssetList::mock(12)] }),
                ExploreSection::Unknown,
                ExploreSection::Assets(ExploreAssets {
                    id: "xstocks".to_string(),
                    name: "xStocks".to_string(),
                    layout: ExploreLayout::Unknown,
                    assets: vec![],
                }),
            ]
        );
    }
}
