use std::error::Error;

use gem_client::{Client, ClientError, ClientExt, RemoteProviderConfig};
use gem_reqwest::{ReqwestClient, builder, default_should_retry, retry};
use primitives::{FiatRate, currency::Currency};
use reqwest::{
    header::{HeaderMap, HeaderValue, USER_AGENT},
    retry::never,
};

use serde::de::DeserializeOwned;

use crate::model::{
    Coin, CoinCategory, CoinGeckoErrorResponse, CoinGeckoResponse, CoinIds, CoinInfo, CoinMarket, CoinMarketsQuery, CoinQuery, CointListQuery, Data, ExchangeRates, Global, MarketChart, MarketChartQuery, Ohlc, OhlcQuery, SearchTrending,
    TopGainersLosers,
};
use crate::target::CoinGeckoTarget;

pub const MAX_MARKETS_PER_PAGE: usize = 250;
const COINGECKO_API_HEADER_KEY: &str = "x-cg-pro-api-key";
pub const USER_AGENT_VALUE: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/91.0.4472.124 Safari/537.36";

#[derive(Debug, Clone)]
pub struct CoinGeckoClient<C: Client> {
    client: C,
}

impl CoinGeckoClient<ReqwestClient> {
    pub fn new(config: RemoteProviderConfig) -> Self {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));
        if !config.key.is_empty() {
            headers.insert(COINGECKO_API_HEADER_KEY, HeaderValue::from_str(&config.key).unwrap());
        }
        let reqwest_client = builder().default_headers(headers).retry(never()).build().unwrap();

        let client = ReqwestClient::new(config.url, reqwest_client);
        Self { client }
    }
}

impl<C: Client> CoinGeckoClient<C> {
    pub fn new_with_client(client: C) -> Self {
        Self { client }
    }

    async fn get_json<T>(&self, target: CoinGeckoTarget) -> Result<T, Box<dyn Error + Send + Sync>>
    where
        T: DeserializeOwned + Send,
    {
        retry(
            || async {
                match self.client.get_or_error::<CoinGeckoResponse<T>, CoinGeckoErrorResponse>(target.clone()).await? {
                    CoinGeckoResponse::Success(data) => Ok(data),
                    CoinGeckoResponse::Error(error) => Err(ClientError::Http { status: 200, body: Some(error) }),
                }
            },
            3,
            |error| match error {
                ClientError::Network(_)
                | ClientError::Timeout
                | ClientError::Http {
                    status: 401 | 429 | 500 | 502 | 503 | 504, ..
                } => true,
                ClientError::Http { status: 200, body: Some(response) } => default_should_retry(response),
                _ => false,
            },
        )
        .await
        .map_err(|error| match error {
            ClientError::Http { status, body: Some(response) } if status == 200 || (status == 404 && response.is_coin_not_found()) => response.into(),
            error => error.to_string().into(),
        })
    }

    pub async fn get_global(&self) -> Result<Global, Box<dyn Error + Send + Sync>> {
        Ok(self.get_json::<Data<Global>>(CoinGeckoTarget::Global).await?.data)
    }

    pub async fn get_search_trending(&self) -> Result<SearchTrending, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::SearchTrending).await
    }

    pub async fn get_top_gainers_losers(&self) -> Result<TopGainersLosers, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::TopGainersLosers).await
    }

    pub async fn get_coin_list(&self) -> Result<Vec<Coin>, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::CoinList {
            query: CointListQuery { include_platform: true },
        })
        .await
    }

    pub async fn get_coin_categories_list(&self) -> Result<Vec<CoinCategory>, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::CoinCategories).await
    }

    pub async fn get_coin_list_new(&self) -> Result<CoinIds, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::NewCoins).await
    }

    pub async fn get_coin_markets(&self, page: usize, per_page: usize) -> Result<Vec<CoinMarket>, Box<dyn Error + Send + Sync>> {
        self.get_coin_markets_query(Some(page), per_page, None, None).await
    }

    pub async fn get_coin_markets_ids(&self, ids: Vec<String>, per_page: usize) -> Result<Vec<CoinMarket>, Box<dyn Error + Send + Sync>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        self.get_coin_markets_query(None, per_page, Some(ids.join(",")), None).await
    }

    async fn get_coin_markets_query(&self, page: Option<usize>, per_page: usize, ids: Option<String>, category: Option<String>) -> Result<Vec<CoinMarket>, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::CoinMarkets {
            query: CoinMarketsQuery {
                vs_currency: "usd",
                order: "market_cap_desc",
                per_page,
                page,
                sparkline: false,
                locale: "en",
                ids,
                category,
                include_rehypothecated: true,
            },
        })
        .await
    }

    pub async fn get_coin(&self, id: &str) -> Result<CoinInfo, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::Coin {
            id: id.to_string(),
            query: CoinQuery::metadata(),
        })
        .await
    }

    pub async fn get_coin_by_contract(&self, platform_id: &str, contract_address: &str) -> Result<CoinInfo, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::CoinByContract {
            platform_id: platform_id.to_string(),
            contract_address: contract_address.to_string(),
        })
        .await
    }

    pub async fn get_fiat_rates(&self) -> Result<Vec<FiatRate>, Box<dyn Error + Send + Sync>> {
        let rates: ExchangeRates = self.get_json(CoinGeckoTarget::ExchangeRates).await?;
        let usd_symbol = Currency::USD.as_ref().to_lowercase();
        let usd_rate = rates.rates.get(&usd_symbol).ok_or("Default fiat currency rate not found")?.value;

        let fiat_rates: Vec<FiatRate> = rates
            .rates
            .into_iter()
            .filter(|(_, rate)| rate.rate_type == "fiat")
            .filter_map(|(identifier, rate)| {
                Some(FiatRate {
                    symbol: identifier.to_uppercase().parse().ok()?,
                    rate: rate.value / usd_rate,
                })
            })
            .collect();
        Ok(fiat_rates)
    }

    pub async fn get_coin_markets_up_to_rank(&self, per_page: usize, rank: usize) -> Result<Vec<CoinMarket>, Box<dyn Error + Send + Sync>> {
        let mut all_coin_markets = Vec::new();
        for page in 1.. {
            let coin_markets = self.get_coin_markets(page, per_page).await?;
            let is_done = coin_markets.is_empty() || coin_markets.iter().filter_map(CoinMarket::effective_market_cap_rank).min().is_some_and(|min_rank| min_rank > rank as i32);
            all_coin_markets.extend(coin_markets);
            if is_done {
                break;
            }
        }
        Ok(all_coin_markets)
    }

    pub async fn get_all_coin_markets_by_category(&self, category: &str, per_page: usize) -> Result<Vec<CoinMarket>, Box<dyn Error + Send + Sync>> {
        let mut all_coin_markets = Vec::new();
        let mut page = 1;

        loop {
            let coin_markets = self.get_coin_markets_query(Some(page), per_page, None, Some(category.to_string())).await?;
            if coin_markets.is_empty() {
                break;
            }

            all_coin_markets.extend(coin_markets);
            page += 1;
        }

        Ok(all_coin_markets)
    }

    pub async fn get_market_chart(&self, coin_id: &str, interval: &str, days: &str) -> Result<MarketChart, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::MarketChart {
            id: coin_id.to_string(),
            query: MarketChartQuery::usd(days, interval),
        })
        .await
    }

    pub async fn get_ohlc(&self, coin_id: &str, days: &str) -> Result<Vec<Ohlc>, Box<dyn Error + Send + Sync>> {
        self.get_json(CoinGeckoTarget::Ohlc {
            id: coin_id.to_string(),
            query: OhlcQuery::usd(days),
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use gem_client::testkit::MockClient;

    use super::*;

    #[tokio::test]
    async fn test_get_fiat_rates_preserves_supported_fiat_and_converts_from_usd() {
        let client = CoinGeckoClient::new_with_client(MockClient::new().with_get(|path| {
            assert_eq!(path, "/api/v3/exchange_rates");
            Ok(include_bytes!("../testdata/exchange_rates.json").to_vec())
        }));

        let rates = client.get_fiat_rates().await.unwrap();
        let rates = rates.into_iter().map(|rate| (rate.symbol.as_ref().to_string(), rate.rate)).collect::<BTreeMap<_, _>>();

        assert_eq!(
            rates,
            BTreeMap::from([("AMD".to_string(), 400.0), ("GEL".to_string(), 2.5), ("MDL".to_string(), 20.0), ("RON".to_string(), 5.0), ("USD".to_string(), 1.0)])
        );
    }

    #[tokio::test(start_paused = true)]
    async fn test_get_coin_list_retries_transient_errors() {
        for response in [
            Err(ClientError::Network("connection interrupted".into())),
            Err(ClientError::Http { status: 503, body: vec![] }),
            Ok(br#"{"error":"request is limited"}"#.to_vec()),
        ] {
            let attempts = Arc::new(AtomicUsize::new(0));
            let recorded = attempts.clone();
            let client = CoinGeckoClient::new_with_client(MockClient::new().with_get(move |_| if recorded.fetch_add(1, Ordering::SeqCst) == 0 { response.clone() } else { Ok(b"[]".to_vec()) }));
            assert_eq!(client.get_coin_list().await.unwrap().len(), 0);
            assert_eq!(attempts.load(Ordering::SeqCst), 2);
        }
    }

    #[tokio::test]
    async fn test_get_coin_list_does_not_retry_permanent_errors() {
        for error in [
            ClientError::Http {
                status: 404,
                body: br#"{"error":"coin not found"}"#.to_vec(),
            },
            ClientError::Serialization("invalid field 503".into()),
        ] {
            let attempts = Arc::new(AtomicUsize::new(0));
            let recorded = attempts.clone();
            let client = CoinGeckoClient::new_with_client(MockClient::new().with_get(move |_| {
                recorded.fetch_add(1, Ordering::SeqCst);
                Err(error.clone())
            }));
            assert!(client.get_coin_list().await.is_err());
            assert_eq!(attempts.load(Ordering::SeqCst), 1);
        }
    }

    #[tokio::test]
    async fn test_get_all_coin_markets_by_category_uses_category_query() {
        let client = MockClient::new().with_get(|path| {
            let body = match path {
                "/api/v3/coins/markets?vs_currency=usd&order=market_cap_desc&per_page=250&page=1&sparkline=false&locale=en&category=xstocks-ecosystem&include_rehypothecated=true" => {
                    r#"[{"id":"tesla-xstock","symbol":"tslax","name":"Tesla xStock","image":"https://example.com/tesla.png"}]"#
                }
                "/api/v3/coins/markets?vs_currency=usd&order=market_cap_desc&per_page=250&page=2&sparkline=false&locale=en&category=xstocks-ecosystem&include_rehypothecated=true" => "[]",
                _ => {
                    return Err(ClientError::Http { status: 404, body: path.as_bytes().to_vec() });
                }
            };
            Ok(body.as_bytes().to_vec())
        });
        let client = CoinGeckoClient::new_with_client(client);

        let markets = client.get_all_coin_markets_by_category("xstocks-ecosystem", MAX_MARKETS_PER_PAGE).await.unwrap();

        assert_eq!(markets.len(), 1);
        assert_eq!(markets[0].id, "tesla-xstock");
    }

    #[tokio::test]
    async fn test_get_coin_markets_up_to_rank_reads_until_a_whole_page_is_past_the_rank() {
        let market = |id: &str, market_cap_rank: Option<i32>, position: i32| CoinMarket {
            market_cap_rank,
            market_cap_rank_with_rehypothecated: Some(position),
            ..CoinMarket::mock_with_id(id)
        };
        let pages = [
            vec![market("bitcoin", Some(1), 1), market("staked-ether", None, 2)],
            vec![market("tether", Some(3), 3), market("ethereum", Some(2), 4)],
            vec![market("ripple", Some(4), 5), market("solana", Some(5), 6)],
        ];
        let client = CoinGeckoClient::new_with_client(MockClient::new().with_get(move |path| {
            let page = pages.iter().enumerate().find(|(index, _)| path.contains(&format!("&page={}&", index + 1))).map(|(_, page)| page.as_slice()).unwrap_or_default();
            Ok(serde_json::to_vec(page).unwrap())
        }));

        let markets = client.get_coin_markets_up_to_rank(2, 2).await.unwrap();

        assert_eq!(markets.iter().map(|market| market.id.as_str()).collect::<Vec<_>>(), vec!["bitcoin", "staked-ether", "tether", "ethereum", "ripple", "solana"]);
    }

    #[tokio::test]
    async fn test_get_coin_categories_list_parses_names() {
        let client = MockClient::new().with_get(|path| {
            let body = match path {
                "/api/v3/coins/categories/list" => r#"[{"category_id":"xstocks-ecosystem","name":"xStocks Ecosystem"}]"#,
                _ => {
                    return Err(ClientError::Http { status: 404, body: path.as_bytes().to_vec() });
                }
            };
            Ok(body.as_bytes().to_vec())
        });
        let client = CoinGeckoClient::new_with_client(client);

        let categories = client.get_coin_categories_list().await.unwrap();

        assert_eq!(categories[0].category_id, "xstocks-ecosystem");
        assert_eq!(categories[0].name, "xStocks Ecosystem");
    }

    #[tokio::test]
    async fn test_get_coin_markets_ids_skips_empty_ids() {
        let client = MockClient::new().with_get(|path| Err(ClientError::Http { status: 500, body: path.as_bytes().to_vec() }));
        let client = CoinGeckoClient::new_with_client(client);

        let markets = client.get_coin_markets_ids(vec![], MAX_MARKETS_PER_PAGE).await.unwrap();

        assert_eq!(markets.len(), 0);
    }
}
