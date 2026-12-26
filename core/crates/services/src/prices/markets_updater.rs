use std::{error::Error, vec};

use crate::prices::MarketsClient;
use coingecko::{CoinGeckoClient, model::Global};
use coinmarketcap::{CoinMarketCapClient, FearAndGreed, GlobalMetrics, GlobalMetricsPoint};
use primitives::{AssetTag, Chain, ChartPeriod, ChartValue, DateTime, MarketDominance, MarketMetric, Markets, MarketsAssets, PriceProvider};

const MARKET_CAP_LIST_LIMIT: usize = 50;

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
            market_cap: metrics.total_market_cap,
            market_cap_change_percentage_24h: metrics.total_market_cap_yesterday_percentage_change,
            assets,
            dominance: self.dominance(global),
            total_volume_24h: metrics.total_volume_24h,
            total_volume_change_percentage_24h: metrics.total_volume_24h_yesterday_percentage_change,
            fear_greed_index: fear_and_greed.value,
        };

        self.markets_client.set_markets(markets.clone()).await?;
        self.update_market_charts(&markets).await
    }

    async fn update_market_charts(&self, markets: &Markets) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let mut histories: Vec<(MarketMetric, ChartPeriod, Vec<ChartValue>)> = Vec::new();
        for period in MarketMetric::MarketCap.chart_periods() {
            let history = self.coin_market_cap_client.get_global_metrics_history(period).await?;
            let values = |value: fn(&GlobalMetricsPoint) -> f64| history.iter().map(|point| chart_value(point.timestamp, value(point))).collect();
            histories.push((MarketMetric::MarketCap, period, values(|point| point.total_market_cap)));
            histories.push((MarketMetric::Volume, period, values(|point| point.total_volume_24h)));
        }

        let fear_and_greed = self.coin_market_cap_client.get_fear_and_greed_history().await?;
        let fear_and_greed: Vec<ChartValue> = fear_and_greed.iter().map(|point| chart_value(DateTime::from_timestamp(point.timestamp as i64), f64::from(point.value))).collect();
        histories.extend(MarketMetric::FearGreed.chart_periods().into_iter().map(|period| (MarketMetric::FearGreed, period, fear_and_greed.clone())));

        let count = histories.len();
        let now = DateTime::now();
        for (metric, period, history) in histories {
            self.markets_client.set_market_chart(metric, period, market_chart(history, metric, period, markets, now)).await?;
        }
        Ok(count)
    }

    async fn update_market_assets(&self) -> Result<MarketsAssets, Box<dyn Error + Send + Sync>> {
        let (trending, top_gainers_losers, coin_markets) = futures::try_join!(
            self.coin_gecko_client.get_search_trending(),
            self.coin_gecko_client.get_top_gainers_losers(),
            self.coin_gecko_client.get_coin_markets(1, MARKET_CAP_LIST_LIMIT)
        )?;

        let provider = PriceProvider::Coingecko;
        let trending = self.markets_client.get_asset_ids_for_provider_price_ids(provider, trending.get_coins_ids()).await?;
        let gainers = self.markets_client.get_asset_ids_for_provider_price_ids(provider, top_gainers_losers.get_gainers_ids()).await?;
        let losers = self.markets_client.get_asset_ids_for_provider_price_ids(provider, top_gainers_losers.get_losers_ids()).await?;
        let market_cap = self.markets_client.get_asset_ids_for_provider_price_ids(provider, coin_markets.into_iter().map(|coin| coin.id).collect()).await?;

        let _ = self.markets_client.set_asset_ids_for_tag(AssetTag::Trending, trending).await;
        let _ = self.markets_client.set_asset_ids_for_tag(AssetTag::Gainers, gainers).await;
        let _ = self.markets_client.set_asset_ids_for_tag(AssetTag::Losers, losers).await;
        let _ = self.markets_client.set_asset_ids_for_tag(AssetTag::MarketCap, market_cap).await;

        self.markets_client.get_market_assets().await
    }

    async fn get_market_stats(&self) -> Result<(Global, GlobalMetrics, FearAndGreed), Box<dyn Error + Send + Sync>> {
        futures::try_join!(self.coin_gecko_client.get_global(), self.coin_market_cap_client.get_global_metrics(), self.coin_market_cap_client.get_fear_and_greed())
    }

    fn dominance(&self, global: Global) -> Vec<MarketDominance> {
        vec![
            MarketDominance {
                asset_id: Chain::Bitcoin.to_string(),
                dominance: *global.market_cap_percentage.get("btc").unwrap_or(&0.0),
            },
            MarketDominance {
                asset_id: Chain::Ethereum.to_string(),
                dominance: *global.market_cap_percentage.get("eth").unwrap_or(&0.0),
            },
            MarketDominance {
                asset_id: Chain::Solana.to_string(),
                dominance: *global.market_cap_percentage.get("sol").unwrap_or(&0.0),
            },
            MarketDominance {
                asset_id: Chain::SmartChain.to_string(),
                dominance: *global.market_cap_percentage.get("bnb").unwrap_or(&0.0),
            },
        ]
    }
}

fn chart_value(date: DateTime, value: f64) -> ChartValue {
    ChartValue { timestamp: date.timestamp() as i32, value }
}

fn market_chart(history: Vec<ChartValue>, metric: MarketMetric, period: ChartPeriod, markets: &Markets, now: DateTime) -> Vec<ChartValue> {
    let start = now.timestamp() - period.minutes() as i64 * 60;
    let current = match metric {
        MarketMetric::MarketCap => markets.market_cap,
        MarketMetric::Volume => markets.total_volume_24h,
        MarketMetric::FearGreed => f64::from(markets.fear_greed_index),
    };
    let mut values: Vec<ChartValue> = history.into_iter().filter(|value| i64::from(value.timestamp) >= start).collect();
    values.push(chart_value(now, current));
    values.sort_by_key(|value| value.timestamp);
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_market_chart_keeps_its_period_and_ends_on_the_figure_the_card_shows() {
        let markets = Markets {
            market_cap: 3000.0,
            market_cap_change_percentage_24h: 0.0,
            assets: MarketsAssets {
                trending: vec![],
                gainers: vec![],
                losers: vec![],
            },
            dominance: vec![],
            total_volume_24h: 200.0,
            total_volume_change_percentage_24h: 0.0,
            fear_greed_index: 64,
        };
        let day = |day: i64| DateTime::from_timestamp(day * 86_400);
        let newest_first = vec![chart_value(day(39), 9.0), chart_value(day(20), 7.0), chart_value(day(1), 5.0)];
        let chart = |metric, period| market_chart(newest_first.clone(), metric, period, &markets, day(40));

        assert_eq!(chart(MarketMetric::FearGreed, ChartPeriod::Week), vec![chart_value(day(39), 9.0), chart_value(day(40), 64.0)]);
        assert_eq!(chart(MarketMetric::FearGreed, ChartPeriod::Month), vec![chart_value(day(20), 7.0), chart_value(day(39), 9.0), chart_value(day(40), 64.0)]);
        assert_eq!(chart(MarketMetric::MarketCap, ChartPeriod::Year).last(), Some(&chart_value(day(40), 3000.0)));
        assert_eq!(chart(MarketMetric::Volume, ChartPeriod::Year).last(), Some(&chart_value(day(40), 200.0)));
    }
}
