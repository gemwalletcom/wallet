use primitives::DateTime;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

pub(crate) const USD_ID: u64 = 2781;

#[derive(Debug, Deserialize)]
pub(crate) struct PriceConversionResponse {
    pub data: PriceConversion,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PriceConversion {
    pub quote: HashMap<String, ConversionQuote>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ConversionQuote {
    pub price: f64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ListingsResponse {
    pub data: Vec<Listing>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Listing {
    pub id: u64,
    #[serde(default)]
    pub platform: Option<Value>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Info {
    pub logo: String,
    #[serde(default)]
    pub platform: Option<Value>,
    #[serde(default)]
    pub contract_address: Vec<ContractAddress>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ContractAddress {
    pub contract_address: String,
    pub platform: Platform,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Platform {
    pub name: String,
    pub coin: PlatformCoin,
}

#[derive(Debug, Deserialize, Clone)]
pub struct PlatformCoin {
    pub slug: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GlobalMetricsResponse {
    pub data: GlobalMetricsData,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GlobalMetricsData {
    pub quote: GlobalMetricsQuote<GlobalMetrics>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GlobalMetricsQuote<T> {
    #[serde(rename = "USD")]
    pub usd: T,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GlobalMetricsHistoryResponse {
    pub data: GlobalMetricsHistory,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GlobalMetricsHistory {
    pub quotes: Vec<GlobalMetricsHistoryQuote>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GlobalMetricsHistoryQuote {
    pub quote: GlobalMetricsQuote<GlobalMetricsPoint>,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct GlobalMetricsPoint {
    pub timestamp: DateTime,
    pub total_market_cap: f64,
    pub total_volume_24h: f64,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct GlobalMetrics {
    pub total_market_cap: f64,
    pub total_market_cap_yesterday_percentage_change: f64,
    pub total_volume_24h: f64,
    pub total_volume_24h_yesterday_percentage_change: f64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FearAndGreedResponse {
    pub data: FearAndGreed,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct FearAndGreed {
    pub value: u32,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FearAndGreedHistoryResponse {
    pub data: Vec<FearAndGreedPoint>,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct FearAndGreedPoint {
    #[serde(deserialize_with = "serde_serializers::deserialize_u64_from_str")]
    pub timestamp: u64,
    pub value: u32,
}

impl Listing {
    pub fn is_token(&self) -> bool {
        self.platform.is_some()
    }
}

impl Info {
    pub fn is_token(&self) -> bool {
        self.platform.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_platform_presence_marks_coinmarketcap_assets_as_tokens() {
        let response: Value = serde_json::from_str(include_str!("../testdata/cryptocurrency_info.json")).unwrap();
        let eth: Info = serde_json::from_value(response["data"]["1027"].clone()).unwrap();
        let usdt: Vec<Info> = serde_json::from_value(response["data"]["USDT"].clone()).unwrap();

        assert!(!eth.is_token());
        assert!(usdt[0].is_token());
    }
}
