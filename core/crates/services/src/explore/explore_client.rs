use std::collections::HashMap;
use std::error::Error;

use primitives::{AssetBasic, AssetId, AssetPriceInfo, ChartPeriod, ChartValue, ExploreAsset, ExploreAssetList, ExploreAssets, ExploreLayout, ExploreMarkets, ExploreResponse, ExploreSection, MarketMetric, Markets};

use crate::assets::AssetsClient;
use crate::prices::{MarketsClient, PriceClient};

const LIST_LIMIT: usize = 3;
const USD_RATE: f64 = 1.0;

pub struct ExploreClient {
    markets: MarketsClient,
    assets: AssetsClient,
    prices: PriceClient,
}

impl ExploreClient {
    pub(crate) fn new(markets: MarketsClient, assets: AssetsClient, prices: PriceClient) -> Self {
        Self { markets, assets, prices }
    }

    pub async fn get_explore(&self) -> Result<ExploreResponse, Box<dyn Error + Send + Sync>> {
        let markets = self.markets.get_markets().await?;
        let asset_ids = [markets.assets.trending.as_slice(), &markets.assets.gainers].concat();
        let (assets, prices) = futures::try_join!(self.assets.get_assets(asset_ids.clone(), USD_RATE), self.prices.get_cache_prices(asset_ids))?;
        Ok(explore_response(&markets, assets, prices))
    }

    pub async fn get_chart(&self, metric: MarketMetric, period: ChartPeriod) -> Result<Vec<ChartValue>, Box<dyn Error + Send + Sync>> {
        self.markets.get_market_chart(metric, period).await
    }
}

fn explore_response(markets: &Markets, assets: Vec<AssetBasic>, prices: Vec<AssetPriceInfo>) -> ExploreResponse {
    let market_caps: HashMap<AssetId, f64> = prices.into_iter().filter_map(|price| Some((price.asset_id, price.market.market_cap?))).collect();
    let assets: HashMap<AssetId, ExploreAsset> = assets
        .into_iter()
        .filter(|asset| asset.properties.is_enabled && asset.price.is_some())
        .map(|asset| {
            let asset_id = asset.asset.id.clone();
            let market_cap = market_caps.get(&asset_id).copied();
            (asset_id, ExploreAsset { asset, market_cap })
        })
        .collect();
    let assets_section = |list, layout, asset_ids: &[AssetId]| {
        let assets: Vec<ExploreAsset> = asset_ids.iter().filter_map(|asset_id| assets.get(asset_id).cloned()).take(LIST_LIMIT).collect();
        (!assets.is_empty()).then_some(ExploreSection::Assets(ExploreAssets { list, layout, assets }))
    };

    ExploreResponse {
        sections: [
            Some(ExploreSection::Markets(explore_markets(markets))),
            assets_section(ExploreAssetList::Trending, ExploreLayout::Cards, &markets.assets.trending),
            assets_section(ExploreAssetList::Gainers, ExploreLayout::Rows, &markets.assets.gainers),
        ]
        .into_iter()
        .flatten()
        .collect(),
    }
}

fn explore_markets(markets: &Markets) -> ExploreMarkets {
    ExploreMarkets {
        market_cap: markets.market_cap,
        market_cap_change_percentage_24h: markets.market_cap_change_percentage_24h,
        total_volume_24h: markets.total_volume_24h,
        total_volume_change_percentage_24h: markets.total_volume_change_percentage_24h,
        fear_greed_index: markets.fear_greed_index,
    }
}

#[cfg(test)]
mod tests {
    use primitives::{Asset, AssetMarket, AssetProperties, Chain, DateTime, MarketsAssets, Price, PriceProvider};

    use super::*;

    fn markets(trending: Vec<Chain>, gainers: Vec<Chain>) -> Markets {
        Markets {
            market_cap: 1000.0,
            market_cap_change_percentage_24h: 1.5,
            assets: MarketsAssets {
                trending: trending.into_iter().map(AssetId::from_chain).collect(),
                gainers: gainers.into_iter().map(AssetId::from_chain).collect(),
                losers: vec![],
            },
            dominance: vec![],
            total_volume_24h: 100.0,
            total_volume_change_percentage_24h: -3.5,
            fear_greed_index: 64,
        }
    }

    fn price() -> Price {
        Price::new(10.0, 2.0, DateTime::default(), PriceProvider::Coingecko)
    }

    fn priced_asset(chain: Chain) -> AssetBasic {
        AssetBasic {
            price: Some(price()),
            ..Asset::from_chain(chain).as_basic_primitive()
        }
    }

    fn listed_chains(response: &ExploreResponse) -> Vec<(ExploreAssetList, Vec<Chain>)> {
        response
            .sections
            .iter()
            .filter_map(|section| match section {
                ExploreSection::Assets(assets) => Some((assets.list, assets.assets.iter().map(|asset| asset.asset.asset.id.chain).collect())),
                ExploreSection::Markets(_) | ExploreSection::Unknown => None,
            })
            .collect()
    }

    #[test]
    fn test_explore_response_lists_the_first_three_priced_enabled_assets_in_market_order() {
        let disabled = AssetBasic {
            properties: AssetProperties {
                is_enabled: false,
                ..AssetProperties::default(AssetId::from_chain(Chain::Tron))
            },
            ..priced_asset(Chain::Tron)
        };
        let unpriced = Asset::from_chain(Chain::Ethereum).as_basic_primitive();
        let assets = [Chain::Zcash, Chain::Solana, Chain::Bitcoin, Chain::Cosmos].into_iter().map(priced_asset).chain([disabled, unpriced]).collect();
        let listed = vec![Chain::Tron, Chain::Zcash, Chain::Ethereum, Chain::Solana, Chain::Bitcoin, Chain::Cosmos];

        let response = explore_response(&markets(listed.clone(), listed), assets, vec![]);

        let shown = vec![Chain::Zcash, Chain::Solana, Chain::Bitcoin];
        assert_eq!(listed_chains(&response), vec![(ExploreAssetList::Trending, shown.clone()), (ExploreAssetList::Gainers, shown)]);
    }

    #[test]
    fn test_explore_response_carries_the_market_figures_and_each_market_cap() {
        let bitcoin = priced_asset(Chain::Bitcoin);
        let market = AssetMarket::mock();
        let market_cap = market.market_cap;
        let prices = vec![AssetPriceInfo {
            asset_id: bitcoin.asset.id.clone(),
            price: price(),
            market,
        }];

        let response = explore_response(&markets(vec![Chain::Bitcoin], vec![]), vec![bitcoin.clone()], prices);

        assert_eq!(
            response.sections,
            vec![
                ExploreSection::Markets(ExploreMarkets {
                    market_cap: 1000.0,
                    market_cap_change_percentage_24h: 1.5,
                    total_volume_24h: 100.0,
                    total_volume_change_percentage_24h: -3.5,
                    fear_greed_index: 64,
                }),
                ExploreSection::Assets(ExploreAssets {
                    list: ExploreAssetList::Trending,
                    layout: ExploreLayout::Cards,
                    assets: vec![ExploreAsset { asset: bitcoin, market_cap }],
                }),
            ],
            "a list with nothing to show is left out"
        );
    }
}
