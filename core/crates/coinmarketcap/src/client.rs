use crate::mapper::map_fiat_rate;
use crate::model::{
    FearAndGreed, FearAndGreedHistoryResponse, FearAndGreedPoint, FearAndGreedResponse, GlobalMetrics, GlobalMetricsHistoryResponse, GlobalMetricsPoint, GlobalMetricsResponse, Info, Listing, ListingsResponse, PriceConversionResponse,
};
use crate::target::CoinMarketCapTarget;
use gem_client::{Client, ClientExt, RemoteProviderConfig};
use gem_reqwest::ReqwestClient;
use primitives::{ChartPeriod, Currency, FiatRate};
use serde_json::Value;
use std::{collections::HashMap, error::Error};

const API_KEY_HEADER: &str = "X-CMC_PRO_API_KEY";

#[derive(Debug, Clone)]
pub struct CoinMarketCapClient<C: Client> {
    client: C,
    api_key: Option<String>,
}

impl CoinMarketCapClient<ReqwestClient> {
    pub fn new_with_reqwest_client(client: reqwest::Client, config: RemoteProviderConfig) -> Self {
        Self::new_with_client_and_api_key(ReqwestClient::new(config.url, client), &config.key)
    }
}

impl<C: Client> CoinMarketCapClient<C> {
    pub fn new_with_client(client: C) -> Self {
        Self { client, api_key: None }
    }

    pub fn new_with_client_and_api_key(client: C, api_key: &str) -> Self {
        Self {
            client,
            api_key: (!api_key.is_empty()).then_some(api_key.to_string()),
        }
    }

    pub async fn get_fiat_rate(&self, currency: &Currency) -> Result<Option<FiatRate>, Box<dyn Error + Send + Sync>> {
        let response = self.client.get::<PriceConversionResponse>(CoinMarketCapTarget::FiatRate { currency: currency.clone() }).headers(self.headers()).await?;
        Ok(map_fiat_rate(response.data, currency))
    }

    pub async fn get_latest_listings(&self, limit: usize) -> Result<Vec<Listing>, Box<dyn Error + Send + Sync>> {
        self.get_listings(CoinMarketCapTarget::LatestListings { limit }).await
    }

    pub async fn get_trending_latest(&self, limit: usize) -> Result<Vec<Listing>, Box<dyn Error + Send + Sync>> {
        self.get_listings(CoinMarketCapTarget::TrendingListings { limit }).await
    }

    pub async fn get_info_by_ids(&self, ids: &[u64]) -> Result<Vec<Info>, Box<dyn Error + Send + Sync>> {
        let value = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        self.get_info(CoinMarketCapTarget::Info { key: "id".to_string(), value }).await
    }

    pub async fn get_info_by_id_or_symbol(&self, id_or_symbol: &str) -> Result<Vec<Info>, Box<dyn Error + Send + Sync>> {
        let key = if id_or_symbol.chars().all(|c| c.is_ascii_digit()) { "id" } else { "symbol" };
        self.get_info(CoinMarketCapTarget::Info {
            key: key.to_string(),
            value: id_or_symbol.to_string(),
        })
        .await
    }

    pub async fn get_global_metrics(&self) -> Result<GlobalMetrics, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get::<GlobalMetricsResponse>(CoinMarketCapTarget::GlobalMetrics).headers(self.headers()).await?.data.quote.usd)
    }

    pub async fn get_global_metrics_history(&self, period: ChartPeriod) -> Result<Vec<GlobalMetricsPoint>, Box<dyn Error + Send + Sync>> {
        let response = self.client.get::<GlobalMetricsHistoryResponse>(CoinMarketCapTarget::GlobalMetricsHistory { period }).headers(self.headers()).await?;
        Ok(response.data.quotes.into_iter().map(|quote| quote.quote.usd).collect())
    }

    pub async fn get_fear_and_greed(&self) -> Result<FearAndGreed, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get::<FearAndGreedResponse>(CoinMarketCapTarget::FearAndGreed).headers(self.headers()).await?.data)
    }

    pub async fn get_fear_and_greed_history(&self) -> Result<Vec<FearAndGreedPoint>, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get::<FearAndGreedHistoryResponse>(CoinMarketCapTarget::FearAndGreedHistory).headers(self.headers()).await?.data)
    }

    async fn get_listings(&self, target: CoinMarketCapTarget) -> Result<Vec<Listing>, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get::<ListingsResponse>(target).headers(self.headers()).await?.data)
    }

    async fn get_info(&self, target: CoinMarketCapTarget) -> Result<Vec<Info>, Box<dyn Error + Send + Sync>> {
        let response: Value = self.client.get(target).headers(self.headers()).await?;
        let Some(data) = response.get("data").and_then(Value::as_object) else {
            return Ok(vec![]);
        };

        let mut infos = Vec::new();
        for value in data.values() {
            if let Ok(info) = serde_json::from_value::<Info>(value.clone()) {
                infos.push(info);
            } else if let Ok(items) = serde_json::from_value::<Vec<Info>>(value.clone()) {
                infos.extend(items);
            }
        }
        Ok(infos)
    }

    fn headers(&self) -> HashMap<String, String> {
        self.api_key.as_ref().map(|api_key| HashMap::from([(API_KEY_HEADER.to_string(), api_key.clone())])).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_client::ClientError;
    use gem_client::testkit::MockClient;
    use primitives::DateTime;
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn test_get_fiat_rate_authentication_and_usd_conversion() {
        let paths = Arc::new(Mutex::new(Vec::new()));
        let requests = paths.clone();
        let client = MockClient::new().with_get_with_headers(move |path, headers| {
            requests.lock().unwrap().push(path.to_string());
            assert_eq!(headers.get("X-CMC_PRO_API_KEY").map(String::as_str), Some("test-api-key"));
            Ok(include_str!("../testdata/fiat_rates.json").as_bytes().to_vec())
        });
        let client = CoinMarketCapClient::new_with_client_and_api_key(client, "test-api-key");
        assert_eq!(client.get_fiat_rate(&Currency::EUR).await.unwrap(), Some(FiatRate { symbol: Currency::EUR, rate: 0.85 }));
        assert_eq!(client.get_fiat_rate(&Currency::GBP).await.unwrap(), Some(FiatRate { symbol: Currency::GBP, rate: 0.75 }));
        assert_eq!(client.get_fiat_rate(&Currency::BYN).await.unwrap(), Some(FiatRate { symbol: Currency::BYN, rate: 3.034959 }));
        assert_eq!(client.get_fiat_rate(&Currency::KZT).await.unwrap(), None);
        assert_eq!(
            *paths.lock().unwrap(),
            vec![
                "/v2/tools/price-conversion?amount=1&id=2781&convert=EUR",
                "/v2/tools/price-conversion?amount=1&id=2781&convert=GBP",
                "/v2/tools/price-conversion?amount=1&id=2781&convert=BYN",
                "/v2/tools/price-conversion?amount=1&id=2781&convert=KZT",
            ]
        );
    }

    #[tokio::test]
    async fn test_get_fiat_rate_propagates_provider_errors() {
        let client = CoinMarketCapClient::new_with_client(MockClient::new().with_get(|_| Err(ClientError::Http { status: 429, body: b"rate limited".to_vec() })));
        assert!(client.get_fiat_rate(&Currency::BYN).await.is_err());
    }

    #[tokio::test]
    async fn test_get_listings_paths() {
        let client = MockClient::new().with_get(|path| {
            let body = match path {
                "/v1/cryptocurrency/listings/latest?limit=2" | "/v1/cryptocurrency/trending/latest?limit=2" => include_str!("../testdata/listings_latest.json"),
                _ => {
                    return Err(gem_client::ClientError::Http { status: 404, body: path.as_bytes().to_vec() });
                }
            };
            Ok(body.as_bytes().to_vec())
        });
        let client = CoinMarketCapClient::new_with_client(client);

        let latest = client.get_latest_listings(2).await.unwrap();
        let trending = client.get_trending_latest(2).await.unwrap();

        assert_eq!(latest.iter().map(|listing| listing.id).collect::<Vec<_>>(), vec![1027, 825]);
        assert_eq!(trending.iter().map(|listing| listing.id).collect::<Vec<_>>(), vec![1027, 825]);
    }

    #[tokio::test]
    async fn test_get_global_metrics_reads_the_usd_quote() {
        let client = MockClient::new().with_get(|path| match path {
            "/v1/global-metrics/quotes/latest" => Ok(include_str!("../testdata/global_metrics_latest.json").as_bytes().to_vec()),
            _ => Err(ClientError::Http { status: 404, body: path.as_bytes().to_vec() }),
        });
        let client = CoinMarketCapClient::new_with_client(client);

        assert_eq!(
            client.get_global_metrics().await.unwrap(),
            GlobalMetrics {
                total_market_cap: 3120532453447.5,
                total_market_cap_yesterday_percentage_change: 1.2418199069428386,
                total_volume_24h: 118470478651.7341,
                total_volume_24h_yesterday_percentage_change: -3.8040976122817,
            }
        );
    }

    #[tokio::test]
    async fn test_get_fear_and_greed() {
        let client = MockClient::new().with_get(|path| match path {
            "/v3/fear-and-greed/latest" => Ok(include_str!("../testdata/fear_and_greed_latest.json").as_bytes().to_vec()),
            _ => Err(ClientError::Http { status: 404, body: path.as_bytes().to_vec() }),
        });
        let client = CoinMarketCapClient::new_with_client(client);

        assert_eq!(client.get_fear_and_greed().await.unwrap(), FearAndGreed { value: 64 });
    }

    #[tokio::test]
    async fn test_history_reads_each_point_of_the_period() {
        let client = MockClient::new().with_get(|path| match path {
            "/v1/global-metrics/quotes/historical?interval=1h&count=168&aux=total_volume_24h" => Ok(include_str!("../testdata/global_metrics_historical.json").as_bytes().to_vec()),
            "/v3/fear-and-greed/historical?limit=365" => Ok(include_str!("../testdata/fear_and_greed_historical.json").as_bytes().to_vec()),
            _ => Err(ClientError::Http { status: 404, body: path.as_bytes().to_vec() }),
        });
        let client = CoinMarketCapClient::new_with_client(client);

        assert_eq!(
            client.get_global_metrics_history(ChartPeriod::Week).await.unwrap(),
            vec![
                GlobalMetricsPoint {
                    timestamp: DateTime::from_timestamp(1797969000),
                    total_market_cap: 1675082887250.36,
                    total_volume_24h: 52608990673.07,
                },
                GlobalMetricsPoint {
                    timestamp: DateTime::from_timestamp(1797972600),
                    total_market_cap: 1715225948265.84,
                    total_volume_24h: 54097817303.39,
                },
            ]
        );
        assert_eq!(
            client.get_fear_and_greed_history().await.unwrap(),
            vec![FearAndGreedPoint { timestamp: 1797897600, value: 9 }, FearAndGreedPoint { timestamp: 1797811200, value: 7 }]
        );
    }

    #[tokio::test]
    async fn test_get_info_parses_id_and_symbol_shapes() {
        let client = MockClient::new().with_get(|path| {
            let body = match path {
                "/v2/cryptocurrency/info?symbol=ETH" => include_str!("../testdata/cryptocurrency_info.json"),
                _ => {
                    return Err(gem_client::ClientError::Http { status: 404, body: path.as_bytes().to_vec() });
                }
            };
            Ok(body.as_bytes().to_vec())
        });
        let client = CoinMarketCapClient::new_with_client(client);

        let infos = client.get_info_by_id_or_symbol("ETH").await.unwrap();

        assert_eq!(infos.len(), 2);
        assert!(infos.iter().any(|info| info.logo.ends_with("/1027.png")));
        assert!(infos.iter().any(|info| info.logo.ends_with("/825.png")));
    }
}
