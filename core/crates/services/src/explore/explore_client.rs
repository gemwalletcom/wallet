use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::sync::Arc;

use cacher::{CacheError, MarketsCacher, PriceCacher};
use futures::TryFutureExt;
use primitives::{AssetBasic, AssetId, AssetPriceInfo, ExploreAssetList, ExploreAssets, ExploreLayout, ExploreMarkets, ExploreResponse, ExploreSection, Markets};

use crate::assets::repository::Repository;

const TRENDING_LIMIT: usize = 3;
const GAINERS_LIMIT: usize = 5;

pub struct ExploreClient {
    markets: Arc<dyn MarketsCacher>,
    assets: Arc<dyn Repository>,
    prices: Arc<dyn PriceCacher>,
}

impl ExploreClient {
    pub(crate) fn new(markets: Arc<dyn MarketsCacher>, assets: Arc<dyn Repository>, prices: Arc<dyn PriceCacher>) -> Self {
        Self { markets, assets, prices }
    }

    pub async fn get_explore(&self, rate: f64) -> Result<ExploreResponse, Box<dyn Error + Send + Sync>> {
        let markets = self.markets.markets().await?.ok_or_else(|| CacheError::not_found_resource("Markets"))?;
        let asset_ids = candidate_asset_ids(&markets);
        let (assets, prices) = futures::try_join!(self.assets.get_assets_basic(asset_ids.clone()).err_into(), self.prices.prices(&asset_ids))?;
        Ok(explore_response(&markets, assets, prices, rate))
    }
}

fn candidate_asset_ids(markets: &Markets) -> Vec<AssetId> {
    let unique: HashSet<&AssetId> = markets.assets.trending.iter().chain(&markets.assets.gainers).collect();
    unique.into_iter().cloned().collect()
}

fn explore_response(markets: &Markets, assets: Vec<AssetBasic>, prices: Vec<AssetPriceInfo>, rate: f64) -> ExploreResponse {
    let prices: HashMap<AssetId, AssetPriceInfo> = prices.into_iter().map(|price| (price.asset_id.clone(), price)).collect();
    let assets: HashMap<AssetId, AssetBasic> = assets
        .into_iter()
        .filter(|asset| asset.properties.is_enabled && prices.contains_key(&asset.asset.id))
        .map(|asset| (asset.asset.id.clone(), asset))
        .collect();
    let listed = |asset_ids: &[AssetId], limit: usize| -> Vec<AssetId> { asset_ids.iter().filter(|asset_id| assets.contains_key(*asset_id)).take(limit).cloned().collect() };

    let lists = [
        (ExploreAssetList::Trending, ExploreLayout::Cards, listed(&markets.assets.trending, TRENDING_LIMIT)),
        (ExploreAssetList::Gainers, ExploreLayout::Rows, listed(&markets.assets.gainers, GAINERS_LIMIT)),
    ];
    let shown: HashSet<AssetId> = lists.iter().flat_map(|(_, _, asset_ids)| asset_ids.clone()).collect();

    let sections = std::iter::once(ExploreSection::Markets(explore_markets(markets, rate)))
        .chain(
            lists
                .into_iter()
                .filter(|(_, _, asset_ids)| !asset_ids.is_empty())
                .map(|(list, layout, asset_ids)| ExploreSection::Assets(ExploreAssets { list, layout, asset_ids })),
        )
        .collect();

    ExploreResponse {
        sections,
        assets: assets.into_values().filter(|asset| shown.contains(&asset.asset.id)).collect(),
        prices: prices.into_values().filter(|price| shown.contains(&price.asset_id)).map(|price| price.with_rate(rate)).collect(),
    }
}

fn explore_markets(markets: &Markets, rate: f64) -> ExploreMarkets {
    ExploreMarkets {
        market_cap: markets.market_cap as f64 * rate,
        market_cap_change_percentage_24h: markets.market_cap_change_percentage_24h as f64,
        total_volume_24h: markets.total_volume_24h as f64 * rate,
        total_volume_change_percentage_24h: markets.total_volume_change_percentage_24h as f64,
        fear_greed_index: markets.fear_greed_index,
    }
}

#[cfg(test)]
mod tests {
    use primitives::{Asset, AssetMarket, Chain, DateTime, MarketsAssets, Price, PriceProvider};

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

    fn price(chain: Chain) -> AssetPriceInfo {
        AssetPriceInfo {
            asset_id: AssetId::from_chain(chain),
            price: Price::new(10.0, 2.0, DateTime::default(), PriceProvider::Coingecko),
            market: AssetMarket::mock(),
        }
    }

    fn sections_asset_ids(response: &ExploreResponse) -> Vec<(ExploreAssetList, Vec<Chain>)> {
        response
            .sections
            .iter()
            .filter_map(|section| match section {
                ExploreSection::Assets(assets) => Some((assets.list, assets.asset_ids.iter().map(|asset_id| asset_id.chain).collect())),
                ExploreSection::Markets(_) | ExploreSection::Unknown => None,
            })
            .collect()
    }

    #[test]
    fn test_explore_response_lists_priced_enabled_assets_in_market_order() {
        let disabled = AssetBasic {
            properties: primitives::AssetProperties {
                is_enabled: false,
                ..primitives::AssetProperties::default(AssetId::from_chain(Chain::Tron))
            },
            ..Asset::from_chain(Chain::Tron).as_basic_primitive()
        };
        let assets = [Chain::Zcash, Chain::Solana, Chain::Bitcoin, Chain::Ethereum, Chain::Cosmos]
            .into_iter()
            .map(|chain| Asset::from_chain(chain).as_basic_primitive())
            .chain([disabled])
            .collect();
        let prices = [Chain::Zcash, Chain::Solana, Chain::Bitcoin, Chain::Tron, Chain::Cosmos].into_iter().map(price).collect();
        let markets = markets(vec![Chain::Tron, Chain::Zcash, Chain::Ethereum, Chain::Solana, Chain::Bitcoin, Chain::Cosmos], vec![Chain::Ethereum, Chain::Zcash]);

        let response = explore_response(&markets, assets, prices, 1.0);

        assert_eq!(
            sections_asset_ids(&response),
            vec![(ExploreAssetList::Trending, vec![Chain::Zcash, Chain::Solana, Chain::Bitcoin]), (ExploreAssetList::Gainers, vec![Chain::Zcash])],
        );
        assert_eq!(response.assets.len(), 3);
        assert_eq!(response.prices.len(), 3);
    }

    #[test]
    fn test_explore_response_converts_values_to_the_currency() {
        let response = explore_response(&markets(vec![Chain::Bitcoin], vec![]), vec![Asset::from_chain(Chain::Bitcoin).as_basic_primitive()], vec![price(Chain::Bitcoin)], 2.0);

        assert_eq!(
            response.sections.first(),
            Some(&ExploreSection::Markets(ExploreMarkets {
                market_cap: 2000.0,
                market_cap_change_percentage_24h: 1.5,
                total_volume_24h: 200.0,
                total_volume_change_percentage_24h: -3.5,
                fear_greed_index: 64,
            }))
        );
        assert_eq!(response.prices[0].price.price, 20.0);
        assert_eq!(response.prices[0].market.market_cap, Some(200.0));
    }

    #[test]
    fn test_explore_response_drops_an_asset_section_with_nothing_to_show() {
        let response = explore_response(&markets(vec![Chain::Bitcoin], vec![]), vec![], vec![], 1.0);

        assert_eq!(response.sections.len(), 1);
        assert!(response.assets.is_empty());
    }
}
