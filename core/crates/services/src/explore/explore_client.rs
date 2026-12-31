use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::error::Error;

use primitives::{AssetBasic, AssetId, AssetList, AssetPriceInfo, AssetTag, ChartPeriod, ChartValue, ExploreAsset, ExploreAssets, ExploreLayout, ExploreLists, ExploreMarkets, ExploreResponse, ExploreSection, MarketMetric, Markets};

use crate::assets::{AssetsClient, SearchClient};
use crate::prices::{MarketsClient, PriceClient};

const LIST_LIMIT: usize = 3;
const LIST_CANDIDATES: usize = 30;
const USD_RATE: f64 = 1.0;

enum SectionSource {
    List { tag_id: String, layout: ExploreLayout },
    Lists,
}

enum SectionContent {
    List(ExploreList),
    Lists(Vec<AssetList>),
}

struct ExploreList {
    id: String,
    name: String,
    layout: ExploreLayout,
    asset_ids: Vec<AssetId>,
}

pub struct ExploreClient {
    markets: MarketsClient,
    assets: AssetsClient,
    prices: PriceClient,
    search: SearchClient,
}

impl ExploreClient {
    pub(crate) fn new(markets: MarketsClient, assets: AssetsClient, prices: PriceClient, search: SearchClient) -> Self {
        Self { markets, assets, prices, search }
    }

    pub async fn get_explore(&self) -> Result<ExploreResponse, Box<dyn Error + Send + Sync>> {
        let sources = section_sources();
        let tag_ids = sources
            .iter()
            .filter_map(|source| match source {
                SectionSource::List { tag_id, .. } => Some(tag_id.clone()),
                SectionSource::Lists => None,
            })
            .collect();
        let (markets, tags, asset_lists) = futures::try_join!(self.markets.get_markets(), self.markets.get_tag_assets(tag_ids), self.search.get_asset_lists())?;
        let contents: Vec<SectionContent> = sources
            .into_iter()
            .filter_map(|source| match source {
                SectionSource::List { tag_id, layout } => {
                    let (tag, asset_ids) = tags.iter().find(|(tag, _)| tag.id == tag_id)?;
                    Some(SectionContent::List(ExploreList {
                        id: tag_id,
                        name: tag.name.clone(),
                        layout,
                        asset_ids: asset_ids.iter().take(LIST_CANDIDATES).cloned().collect(),
                    }))
                }
                SectionSource::Lists => Some(SectionContent::Lists(asset_lists.clone())),
            })
            .collect();
        let asset_ids: Vec<AssetId> = contents
            .iter()
            .flat_map(|content| match content {
                SectionContent::List(list) => list.asset_ids.as_slice(),
                SectionContent::Lists(_) => &[],
            })
            .cloned()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let (assets, prices) = futures::try_join!(self.assets.get_assets(asset_ids.clone(), USD_RATE), self.prices.get_cache_prices(asset_ids))?;
        Ok(explore_response(&markets, contents, assets, prices))
    }

    pub async fn get_chart(&self, metric: MarketMetric, period: ChartPeriod) -> Result<Vec<ChartValue>, Box<dyn Error + Send + Sync>> {
        self.markets.get_market_chart(metric, period).await
    }
}

fn section_sources() -> Vec<SectionSource> {
    let list = |tag: AssetTag, layout: ExploreLayout| SectionSource::List { tag_id: tag.as_ref().to_string(), layout };
    vec![
        list(AssetTag::Trending, ExploreLayout::Cards),
        list(AssetTag::Gainers, ExploreLayout::Rows),
        list(AssetTag::Losers, ExploreLayout::Rows),
        list(AssetTag::TrendingFiatPurchase, ExploreLayout::Rows),
        SectionSource::Lists,
        list(AssetTag::MarketCap, ExploreLayout::Rows),
    ]
}

fn explore_response(markets: &Markets, contents: Vec<SectionContent>, assets: Vec<AssetBasic>, prices: Vec<AssetPriceInfo>) -> ExploreResponse {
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
    let sections = contents.into_iter().filter_map(|content| match content {
        SectionContent::List(list) => assets_section(list, &assets),
        SectionContent::Lists(lists) => lists_section(lists),
    });

    ExploreResponse {
        sections: std::iter::once(ExploreSection::Markets(explore_markets(markets))).chain(sections).collect(),
    }
}

fn assets_section(list: ExploreList, assets: &HashMap<AssetId, ExploreAsset>) -> Option<ExploreSection> {
    let mut symbols = HashSet::new();
    let assets: Vec<ExploreAsset> = list
        .asset_ids
        .iter()
        .filter_map(|asset_id| assets.get(asset_id).cloned())
        .filter(|asset| symbols.insert(asset.asset.asset.symbol.clone()))
        .take(LIST_LIMIT)
        .collect();
    (!assets.is_empty()).then_some(ExploreSection::Assets(ExploreAssets {
        id: list.id,
        name: list.name,
        layout: list.layout,
        assets,
    }))
}

fn lists_section(mut lists: Vec<AssetList>) -> Option<ExploreSection> {
    lists.sort_by_key(|list| Reverse(list.count));
    (!lists.is_empty()).then_some(ExploreSection::Lists(ExploreLists { lists }))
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

    fn markets() -> Markets {
        Markets {
            market_cap: 1000.0,
            market_cap_change_percentage_24h: 1.5,
            assets: MarketsAssets {
                trending: vec![],
                gainers: vec![],
                losers: vec![],
            },
            dominance: vec![],
            total_volume_24h: 100.0,
            total_volume_change_percentage_24h: -3.5,
            fear_greed_index: 64,
        }
    }

    fn list(id: &str, chains: Vec<Chain>) -> SectionContent {
        SectionContent::List(ExploreList {
            id: id.to_string(),
            name: id.to_uppercase(),
            layout: ExploreLayout::Cards,
            asset_ids: chains.into_iter().map(AssetId::from_chain).collect(),
        })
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

    fn listed_chains(response: &ExploreResponse) -> Vec<(String, Vec<Chain>)> {
        response
            .sections
            .iter()
            .filter_map(|section| match section {
                ExploreSection::Assets(assets) => Some((assets.id.clone(), assets.assets.iter().map(|asset| asset.asset.asset.id.chain).collect())),
                ExploreSection::Markets(_) | ExploreSection::Lists(_) | ExploreSection::Unknown => None,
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

        let response = explore_response(&markets(), vec![list("xstocks", listed.clone()), list("trending", listed)], assets, vec![]);

        let shown = vec![Chain::Zcash, Chain::Solana, Chain::Bitcoin];
        assert_eq!(listed_chains(&response), vec![("xstocks".to_string(), shown.clone()), ("trending".to_string(), shown)]);
    }

    #[test]
    fn test_explore_response_lists_a_coin_on_several_chains_once() {
        let listed = vec![Chain::Ethereum, Chain::Base, Chain::Arbitrum, Chain::Solana];

        let response = explore_response(&markets(), vec![list("market_cap", listed.clone())], listed.into_iter().map(priced_asset).collect(), vec![]);

        assert_eq!(listed_chains(&response), vec![("market_cap".to_string(), vec![Chain::Ethereum, Chain::Solana])]);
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

        let response = explore_response(&markets(), vec![list("trending", vec![Chain::Bitcoin]), list("gainers", vec![])], vec![bitcoin.clone()], prices);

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
                    id: "trending".to_string(),
                    name: "TRENDING".to_string(),
                    layout: ExploreLayout::Cards,
                    assets: vec![ExploreAsset { asset: bitcoin, market_cap }],
                }),
            ],
            "a list with nothing to show is left out"
        );
    }

    #[test]
    fn test_explore_response_shows_the_lists_largest_first_beside_a_single_list() {
        let contents = vec![SectionContent::Lists(vec![AssetList::mock(62), AssetList::mock(452)]), list("xstocks", vec![Chain::Solana]), SectionContent::Lists(vec![])];

        let response = explore_response(&markets(), contents, vec![priced_asset(Chain::Solana)], vec![]);

        assert_eq!(response.sections.len(), 3, "a lists section with no lists is left out");
        assert_eq!(
            response.sections[1],
            ExploreSection::Lists(ExploreLists {
                lists: vec![AssetList::mock(452), AssetList::mock(62)]
            })
        );
        assert_eq!(listed_chains(&response), vec![("xstocks".to_string(), vec![Chain::Solana])]);
    }
}
