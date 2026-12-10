use std::{error::Error, vec};

use crate::prices::MarketsClient;
use coingecko::{CoinGeckoClient, model::Global};
use coinmarketcap::{CoinMarketCapClient, FearAndGreed, GlobalMetrics};
use primitives::{AssetTag, Chain, MarketDominance, Markets, MarketsAssets, PriceProvider};

pub struct MarketsUpdater {
    markets_client: MarketsClient,
    coin_gecko_client: CoinGeckoClient,
    coin_market_cap_client: CoinMarketCapClient,
}

impl MarketsUpdater {
    pub fn new(markets_client: MarketsClient, coin_gecko_client: CoinGeckoClient, coin_market_cap_client: CoinMarketCapClient) -> Self {
        Self {
            markets_client,
            coin_gecko_client,
            coin_market_cap_client,
        }
    }

    pub async fn update_markets(&self) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let (assets, stats) = futures::join!(self.update_market_assets(), self.get_market_stats());
        let (assets, (global, metrics, fear_and_greed)) = (assets?, stats?);

        let markets = Markets {
            market_cap: metrics.total_market_cap as f32,
            market_cap_change_percentage_24h: metrics.total_market_cap_yesterday_percentage_change as f32,
            assets,
            dominance: self.dominance(global),
            total_volume_24h: metrics.total_volume_24h as f32,
            total_volume_change_percentage_24h: metrics.total_volume_24h_yesterday_percentage_change as f32,
            fear_greed_index: fear_and_greed.value,
        };

        self.markets_client.set_markets(markets).await?;

        Ok(1)
    }

    async fn update_market_assets(&self) -> Result<MarketsAssets, Box<dyn Error + Send + Sync>> {
        let (trending, top_gainers_losers) = futures::try_join!(self.coin_gecko_client.get_search_trending(), self.coin_gecko_client.get_top_gainers_losers())?;

        let provider = PriceProvider::Coingecko;
        let trending = self.markets_client.get_asset_ids_for_provider_price_ids(provider, trending.get_coins_ids()).await?;
        let gainers = self.markets_client.get_asset_ids_for_provider_price_ids(provider, top_gainers_losers.get_gainers_ids()).await?;
        let losers = self.markets_client.get_asset_ids_for_provider_price_ids(provider, top_gainers_losers.get_losers_ids()).await?;

        let _ = self.markets_client.set_asset_ids_for_tag(AssetTag::Trending, trending).await;
        let _ = self.markets_client.set_asset_ids_for_tag(AssetTag::Gainers, gainers).await;
        let _ = self.markets_client.set_asset_ids_for_tag(AssetTag::Losers, losers).await;

        self.markets_client.get_market_assets().await
    }

    async fn get_market_stats(&self) -> Result<(Global, GlobalMetrics, FearAndGreed), Box<dyn Error + Send + Sync>> {
        futures::try_join!(self.coin_gecko_client.get_global(), self.coin_market_cap_client.get_global_metrics(), self.coin_market_cap_client.get_fear_and_greed())
    }

    fn dominance(&self, global: Global) -> Vec<MarketDominance> {
        vec![
            MarketDominance {
                asset_id: Chain::Bitcoin.to_string(),
                dominance: *global.market_cap_percentage.get("btc").unwrap_or(&0.0) as f32,
            },
            MarketDominance {
                asset_id: Chain::Ethereum.to_string(),
                dominance: *global.market_cap_percentage.get("eth").unwrap_or(&0.0) as f32,
            },
            MarketDominance {
                asset_id: Chain::Solana.to_string(),
                dominance: *global.market_cap_percentage.get("sol").unwrap_or(&0.0) as f32,
            },
            MarketDominance {
                asset_id: Chain::SmartChain.to_string(),
                dominance: *global.market_cap_percentage.get("bnb").unwrap_or(&0.0) as f32,
            },
        ]
    }
}
