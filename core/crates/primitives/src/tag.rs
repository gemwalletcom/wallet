use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter, EnumString, IntoEnumIterator};

#[derive(Clone, Debug, Serialize, Deserialize, EnumIter, AsRefStr, EnumString)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum AssetTag {
    Trending,
    TrendingFiatPurchase,
    Gainers,
    Losers,
    MarketCap,
    New,
    Stablecoins,
}

impl AssetTag {
    pub fn all() -> Vec<Self> {
        Self::iter().collect::<Vec<_>>()
    }
}
