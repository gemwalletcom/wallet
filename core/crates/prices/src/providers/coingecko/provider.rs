use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::time::Duration;

use async_trait::async_trait;
use coingecko::{CoinGeckoErrorResponse, CoinInfo, MAX_MARKETS_PER_PAGE, client::CoinGeckoClient, get_coingecko_market_id_for_chain, get_coingecko_platform_id_for_chain};
use gem_client::{Client, RemoteProviderConfig};
use gem_reqwest::ReqwestClient;
use gem_tracing::warn_with_fields;
use primitives::{AssetId, Chain, ChartCandleStick, ChartPeriod, ChartValue, DurationExt, FiatRate, FiatRateProvider};

use crate::{AssetPriceFull, AssetPriceMapping, FiatRatesProvider, PriceAssetsProvider, PriceProvider, PriceProviderAsset, PriceProviderAssetMetadata};

use super::mapper::{map_coin_info_metadata, map_coin_mappings, map_coin_markets, map_coins_to_assets, map_coins_to_mappings, map_market_chart, map_ohlc, ohlc_days};

pub struct CoinGeckoPricesProvider<C: Client = ReqwestClient> {
    client: CoinGeckoClient<C>,
}

impl CoinGeckoPricesProvider<ReqwestClient> {
    pub fn new(config: RemoteProviderConfig) -> Self {
        Self { client: CoinGeckoClient::new(config) }
    }
}

#[async_trait]
impl<C: Client + 'static> FiatRatesProvider for CoinGeckoPricesProvider<C> {
    fn provider(&self) -> FiatRateProvider {
        FiatRateProvider::Coingecko
    }

    async fn get_fiat_rates(&self) -> Result<Vec<FiatRate>, Box<dyn Error + Send + Sync>> {
        self.client.get_fiat_rates().await
    }
}

#[async_trait]
impl<C: Client + 'static> PriceAssetsProvider for CoinGeckoPricesProvider<C> {
    fn provider(&self) -> PriceProvider {
        PriceProvider::Coingecko
    }

    async fn get_assets(&self, limit: usize) -> Result<Vec<PriceProviderAsset>, Box<dyn Error + Send + Sync>> {
        let mut markets_by_id: HashMap<String, _> = self
            .client
            .get_coin_markets_up_to_rank(MAX_MARKETS_PER_PAGE, limit)
            .await?
            .into_iter()
            .filter(|m| m.effective_market_cap_rank().is_some_and(|rank| (1..=limit as i32).contains(&rank)))
            .map(|m| (m.id.clone(), m))
            .collect();

        let native_ids: Vec<String> = Chain::all()
            .into_iter()
            .filter_map(get_coingecko_market_id_for_chain)
            .map(str::to_string)
            .collect::<HashSet<_>>()
            .into_iter()
            .filter(|id| !markets_by_id.contains_key(id))
            .collect();
        if !native_ids.is_empty() {
            let native_markets = self.client.get_coin_markets_ids(native_ids, MAX_MARKETS_PER_PAGE).await?;
            markets_by_id.extend(native_markets.into_iter().map(|market| (market.id.clone(), market)));
        }

        let coins = self.client.get_coin_list().await?.into_iter().filter(|c| markets_by_id.contains_key(&c.id)).collect();
        Ok(map_coins_to_assets(coins, markets_by_id))
    }

    async fn get_assets_new(&self) -> Result<Vec<PriceProviderAsset>, Box<dyn Error + Send + Sync>> {
        let ids: HashSet<String> = self.client.get_search_trending().await?.get_coins_ids().into_iter().chain(self.client.get_coin_list_new().await?.ids()).collect();
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let coins = self.client.get_coin_list().await?.into_iter().filter(|c| ids.contains(&c.id)).collect();
        Ok(map_coins_to_mappings(coins).into_iter().map(|m| PriceProviderAsset::new(m, None)).collect())
    }

    async fn get_mappings_for_asset_id(&self, asset_id: &AssetId) -> Result<Vec<AssetPriceMapping>, Box<dyn Error + Send + Sync>> {
        if asset_id.is_native() {
            return Ok(get_coingecko_market_id_for_chain(asset_id.chain).map(|id| AssetPriceMapping::new(asset_id.clone(), id.to_string())).into_iter().collect());
        }
        let (Some(platform_id), Some(contract)) = (get_coingecko_platform_id_for_chain(asset_id.chain), coingecko_contract(asset_id)) else {
            return Ok(vec![]);
        };
        let Some(coin_info) = optional_coin(self.client.get_coin_by_contract(platform_id, &contract).await)? else {
            return Ok(vec![]);
        };
        Ok(vec![AssetPriceMapping::new(asset_id.clone(), coin_info.id)])
    }

    async fn get_mappings_for_price_id(&self, provider_price_id: &str) -> Result<Vec<AssetPriceMapping>, Box<dyn Error + Send + Sync>> {
        let Some(coin_info) = optional_coin(self.client.get_coin(provider_price_id).await)? else {
            return Ok(vec![]);
        };
        Ok(map_coin_mappings(&coin_info.id, &coin_info.platforms))
    }

    async fn get_assets_metadata(&self, mappings: Vec<AssetPriceMapping>) -> Result<Vec<PriceProviderAssetMetadata>, Box<dyn Error + Send + Sync>> {
        let grouped = mappings.into_iter().fold(HashMap::new(), |mut grouped, mapping| {
            grouped.entry(mapping.provider_price_id.clone()).or_insert_with(Vec::new).push(mapping);
            grouped
        });
        let mut metadata = Vec::new();
        for (provider_price_id, mappings) in grouped {
            match optional_coin(self.client.get_coin(&provider_price_id).await)? {
                Some(coin_info) => metadata.extend(map_coin_info_metadata(mappings, coin_info)),
                None => {
                    warn_with_fields!("skip unavailable price asset metadata", provider = PriceProvider::Coingecko.as_ref(), provider_price_id = provider_price_id.as_str());
                }
            }
        }
        Ok(metadata)
    }

    async fn get_prices(&self, mappings: Vec<AssetPriceMapping>) -> Result<Vec<AssetPriceFull>, Box<dyn Error + Send + Sync>> {
        if mappings.is_empty() {
            return Ok(vec![]);
        }

        let by_id = mappings.into_iter().fold(HashMap::<String, Vec<AssetPriceMapping>>::new(), |mut by_id, mapping| {
            by_id.entry(mapping.provider_price_id.clone()).or_default().push(mapping);
            by_id
        });
        let ids: Vec<String> = by_id.keys().cloned().collect();
        let mut out = Vec::with_capacity(by_id.len());
        for chunk in ids.chunks(MAX_MARKETS_PER_PAGE) {
            let coin_markets = self.client.get_coin_markets_ids(chunk.to_vec(), MAX_MARKETS_PER_PAGE).await?;
            out.extend(map_coin_markets(coin_markets, &by_id));
        }
        Ok(out)
    }

    async fn get_charts_daily(&self, provider_price_id: &str) -> Result<Vec<ChartValue>, Box<dyn Error + Send + Sync>> {
        let chart = self.client.get_market_chart(provider_price_id, "daily", "max").await?;
        Ok(map_market_chart(chart))
    }

    async fn get_charts_hourly(&self, provider_price_id: &str, duration: Duration) -> Result<Vec<ChartValue>, Box<dyn Error + Send + Sync>> {
        let days = duration.as_days_ceil().max(1).to_string();
        let chart = self.client.get_market_chart(provider_price_id, "hourly", &days).await?;
        Ok(map_market_chart(chart))
    }

    async fn get_candles(&self, provider_price_id: &str, period: ChartPeriod) -> Result<Vec<ChartCandleStick>, Box<dyn Error + Send + Sync>> {
        Ok(map_ohlc(self.client.get_ohlc(provider_price_id, ohlc_days(period)).await?))
    }
}

fn coingecko_contract(asset_id: &AssetId) -> Option<String> {
    match asset_id.chain {
        Chain::Stellar => asset_id.split_sub_token_parts().map(|(issuer, code)| format!("{code}-{issuer}")),
        _ => asset_id.token_id.clone(),
    }
}

fn optional_coin(result: Result<CoinInfo, Box<dyn Error + Send + Sync>>) -> Result<Option<CoinInfo>, Box<dyn Error + Send + Sync>> {
    match result {
        Ok(coin) => Ok(Some(coin)),
        Err(error) if error.downcast_ref::<CoinGeckoErrorResponse>().is_some_and(CoinGeckoErrorResponse::is_coin_not_found) => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};

    use coingecko::{Coin, CoinMarket};
    use gem_client::{ClientError, testkit::MockClient};
    use primitives::{Chain, DateTime};

    use super::*;

    #[tokio::test]
    async fn test_get_mappings_for_native_asset_id() {
        let provider = CoinGeckoPricesProvider {
            client: CoinGeckoClient::new_with_client(MockClient::new()),
        };

        let mappings = provider.get_mappings_for_asset_id(&Chain::Arc.as_asset_id()).await.unwrap();

        assert_eq!(mappings.len(), 1);
        assert_eq!(mappings[0].asset_id, Chain::Arc.as_asset_id());
        assert_eq!(mappings[0].provider_price_id, "usd-coin");
        assert!(provider.get_mappings_for_asset_id(&Chain::Tempo.as_asset_id()).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_get_assets_keeps_coins_up_to_the_rank_limit_past_rehypothecated_positions() {
        let market = |id: &str, market_cap_rank: Option<i32>, position: i32| CoinMarket {
            market_cap_rank,
            market_cap_rank_with_rehypothecated: Some(position),
            ..CoinMarket::mock_with_id(id)
        };
        let markets = vec![market("bitcoin", Some(1), 1), market("staked-ether", None, 2), market("ethereum", Some(2), 3), market("tether", Some(3), 4)];
        let coin = |id: &str, contract: &str| Coin {
            id: id.to_string(),
            symbol: String::new(),
            name: String::new(),
            platforms: HashMap::from([("ethereum".to_string(), Some(contract.to_string()))]),
        };
        let coins = vec![
            coin("bitcoin", "0xae7ab96520de3a18e5e111b5eaab095312d7fe84"),
            coin("staked-ether", "0xae7ab96520de3a18e5e111b5eaab095312d7fe85"),
            coin("ethereum", "0xae7ab96520de3a18e5e111b5eaab095312d7fe86"),
            coin("tether", "0xae7ab96520de3a18e5e111b5eaab095312d7fe87"),
        ];
        let client = MockClient::new().with_get(move |path| {
            Ok(match path {
                "/api/v3/coins/list?include_platform=true" => serde_json::to_vec(&coins).unwrap(),
                path if path.contains("&page=1&") => serde_json::to_vec(&markets).unwrap(),
                _ => b"[]".to_vec(),
            })
        });
        let provider = CoinGeckoPricesProvider {
            client: CoinGeckoClient::new_with_client(client),
        };

        let assets = provider.get_assets(2).await.unwrap();
        let price_ids: BTreeSet<&str> = assets.iter().map(|asset| asset.mapping.provider_price_id.as_str()).collect();

        assert_eq!(price_ids, BTreeSet::from(["bitcoin", "ethereum", "staked-ether"]));
    }

    #[tokio::test]
    async fn test_get_assets_metadata_skips_unavailable_coin() {
        let paths = Arc::new(Mutex::new(Vec::new()));
        let recorded_paths = paths.clone();
        let client = MockClient::new().with_get(move |path| {
            recorded_paths.lock().unwrap().push(path.to_string());
            match path {
                value if value.starts_with("/api/v3/coins/bitcoin?") => Ok(include_str!("../../../testdata/coingecko/coin_info_bitcoin.json").as_bytes().to_vec()),
                value if value.starts_with("/api/v3/coins/removed?") => Err(ClientError::Http {
                    status: 404,
                    body: br#"{"error":"coin not found"}"#.to_vec(),
                }),
                _ => Err(ClientError::Http { status: 404, body: vec![] }),
            }
        });
        let provider = CoinGeckoPricesProvider {
            client: CoinGeckoClient::new_with_client(client),
        };
        let mappings = vec![
            AssetPriceMapping::new(Chain::Bitcoin.as_asset_id(), "bitcoin".to_string()),
            AssetPriceMapping::new(Chain::Ethereum.as_asset_id(), "removed".to_string()),
        ];

        let metadata = provider.get_assets_metadata(mappings).await.unwrap();
        let mut paths = paths.lock().unwrap().clone();
        paths.sort();

        assert_eq!(metadata.len(), 1);
        assert_eq!(metadata[0].asset_id, Chain::Bitcoin.as_asset_id());
        assert_eq!(
            paths,
            vec![
                "/api/v3/coins/bitcoin?market_data=false&community_data=true&tickers=false&localization=true&developer_data=true",
                "/api/v3/coins/removed?market_data=false&community_data=true&tickers=false&localization=true&developer_data=true",
            ]
        );
    }

    #[tokio::test]
    async fn test_get_assets_metadata_returns_transient_error() {
        let client = MockClient::new().with_get(|_| Err(ClientError::Serialization("temporary response error".to_string())));
        let provider = CoinGeckoPricesProvider {
            client: CoinGeckoClient::new_with_client(client),
        };
        let mappings = vec![AssetPriceMapping::new(Chain::Bitcoin.as_asset_id(), "bitcoin".to_string())];

        let error = provider.get_assets_metadata(mappings).await.unwrap_err();

        assert_eq!(error.to_string(), "temporary response error");
    }

    #[tokio::test]
    async fn test_get_assets_metadata_preserves_unknown_not_found_errors() {
        let client = MockClient::new().with_get(|_| {
            Err(ClientError::Http {
                status: 404,
                body: b"route not found".to_vec(),
            })
        });
        let provider = CoinGeckoPricesProvider {
            client: CoinGeckoClient::new_with_client(client),
        };
        let mappings = vec![AssetPriceMapping::new(Chain::Bitcoin.as_asset_id(), "bitcoin".to_string())];
        assert_eq!(provider.get_assets_metadata(mappings).await.unwrap_err().to_string(), "HTTP error: status 404");
    }

    #[tokio::test]
    async fn test_get_mappings_for_asset_id_returns_empty_when_coin_is_unavailable() {
        let client = MockClient::new().with_get(|_| {
            Err(ClientError::Http {
                status: 404,
                body: br#"{"error":"coin not found"}"#.to_vec(),
            })
        });
        let provider = CoinGeckoPricesProvider {
            client: CoinGeckoClient::new_with_client(client),
        };
        let asset_id = AssetId::from_token(Chain::Ethereum, "0x123");

        let mappings = provider.get_mappings_for_asset_id(&asset_id).await.unwrap();

        assert!(mappings.is_empty());
    }

    #[tokio::test]
    async fn test_get_mappings_for_stellar_asset_id_asks_for_coingecko_contract() {
        let client = MockClient::new().with_get(|path| {
            assert_eq!(path, "/api/v3/coins/stellar/contract/EURC-GDHU6WRG4IEQXM5NZ4BMPKOXHW76MZM4Y2IEMFDVXBSDP6SJY4ITNPP2");
            Err(ClientError::Http {
                status: 404,
                body: br#"{"error":"coin not found"}"#.to_vec(),
            })
        });
        let provider = CoinGeckoPricesProvider {
            client: CoinGeckoClient::new_with_client(client),
        };
        let asset_id = AssetId::from_token(Chain::Stellar, "GDHU6WRG4IEQXM5NZ4BMPKOXHW76MZM4Y2IEMFDVXBSDP6SJY4ITNPP2::EURC");

        assert!(provider.get_mappings_for_asset_id(&asset_id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_get_candles_asks_for_the_period_and_maps_the_response() {
        let client = MockClient::new().with_get(|path| {
            assert_eq!(path, "/api/v3/coins/bitcoin/ohlc?vs_currency=usd&days=7&precision=full");
            Ok(br#"[[1700000000000,1.5,3.0,1.0,2.5]]"#.to_vec())
        });
        let provider = CoinGeckoPricesProvider {
            client: CoinGeckoClient::new_with_client(client),
        };

        let candles = provider.get_candles("bitcoin", ChartPeriod::Week).await.unwrap();

        assert_eq!(
            candles,
            vec![ChartCandleStick {
                date: DateTime::from_timestamp(1_700_000_000),
                open: 1.5,
                high: 3.0,
                low: 1.0,
                close: 2.5,
                volume: 0.0,
            }]
        );
    }
}
