use std::collections::HashMap;
use std::str::FromStr;

use primitives::{AssetBasic, AssetId, AssetPrice, AssetTag, ExploreAsset, ExploreAssets, ExploreLayout, ExploreLists, ExploreMarkets, ExploreResponse, ExploreSection, FiatRate, MarketMetric};

use super::model::{GemExplore, GemExploreAssetItem, GemExploreLayout, GemExploreList, GemExploreSection, GemExploreStat, GemExploreStatContent};
use crate::formatted_number::GemFormattedNumber;
use crate::percentage::GemPercentageStyle;
use crate::precision::GemCurrencyStyle;
use crate::services::assets::icon::asset_icon;
use crate::services::assets::model::{GemAssetItemRow, GemAssetItemTrailing, GemRowText, search_list_rows};
use crate::services::assets::rules::price_row;
use crate::services::collections::unique_by;
use crate::services::error::GemServiceError;
use crate::services::search::GemSearchScope;

const FEAR_GREED_MAX: u32 = 100;
const LISTS_PREVIEW_LIMIT: usize = 3;

pub(super) fn refreshed(explore: GemExplore, sections: Result<Vec<GemExploreSection>, GemServiceError>) -> GemExplore {
    let load = explore.load().data(sections);
    GemExplore { state: load.state, sections: load.value }
}

pub(super) fn assets(response: &ExploreResponse) -> Vec<AssetBasic> {
    let assets = response.sections.iter().flat_map(|section| match section {
        ExploreSection::Assets(section) => section.assets.as_slice(),
        ExploreSection::Markets(_) | ExploreSection::Lists(_) | ExploreSection::Unknown => &[],
    });
    unique_by(assets.map(|asset| asset.asset.clone()), |asset| asset.asset.id.clone())
}

pub(super) fn sections(response: &ExploreResponse, prices: &[AssetPrice], rate: &FiatRate) -> Vec<GemExploreSection> {
    let prices: HashMap<&AssetId, &AssetPrice> = prices.iter().map(|price| (&price.asset_id, price)).collect();
    response
        .sections
        .iter()
        .filter_map(|section| match section {
            ExploreSection::Markets(markets) => Some(GemExploreSection::Markets { stats: market_stats(markets, rate) }),
            ExploreSection::Assets(section) => assets_section(section, &prices, rate),
            ExploreSection::Lists(section) => lists_section(section),
            ExploreSection::Unknown => None,
        })
        .collect()
}

fn assets_section(section: &ExploreAssets, prices: &HashMap<&AssetId, &AssetPrice>, rate: &FiatRate) -> Option<GemExploreSection> {
    let layout = explore_layout(section.layout)?;
    let items: Vec<GemExploreAssetItem> = section
        .assets
        .iter()
        .filter_map(|asset| {
            let price = prices.get(&asset.asset.asset.id)?;
            Some(GemExploreAssetItem {
                asset: asset.asset.asset.clone(),
                row: asset_row(asset, price, layout, rate),
            })
        })
        .collect();
    (!items.is_empty()).then(|| GemExploreSection::Assets {
        list: explore_list(section),
        layout,
        scope: GemSearchScope::List { id: section.id.clone() },
        items,
    })
}

fn lists_section(section: &ExploreLists) -> Option<GemExploreSection> {
    let lists = section.lists.clone();
    (!lists.is_empty()).then(|| GemExploreSection::Lists {
        rows: search_list_rows(lists.iter().take(LISTS_PREVIEW_LIMIT).cloned().collect()),
        has_more: lists.len() > LISTS_PREVIEW_LIMIT,
        lists,
    })
}

fn explore_list(section: &ExploreAssets) -> GemExploreList {
    match AssetTag::from_str(&section.id) {
        Ok(AssetTag::Trending) => GemExploreList::Trending,
        Ok(AssetTag::Gainers) => GemExploreList::Gainers,
        Ok(AssetTag::Losers) => GemExploreList::Losers,
        Ok(AssetTag::TrendingFiatPurchase) => GemExploreList::Popular,
        Ok(AssetTag::MarketCap) => GemExploreList::MarketCap,
        Ok(AssetTag::New | AssetTag::Stablecoins) | Err(_) => GemExploreList::Named { name: section.name.clone() },
    }
}

fn explore_layout(layout: ExploreLayout) -> Option<GemExploreLayout> {
    match layout {
        ExploreLayout::Cards => Some(GemExploreLayout::Cards),
        ExploreLayout::Rows => Some(GemExploreLayout::Rows),
        ExploreLayout::Unknown => None,
    }
}

fn asset_row(asset: &ExploreAsset, price: &AssetPrice, layout: GemExploreLayout, rate: &FiatRate) -> GemAssetItemRow {
    let prices = price_row(Some(price.price), Some(price.price_change_percentage_24h), rate.symbol.clone(), GemCurrencyStyle::Short);
    let change = prices.change.map(GemRowText::number);
    let row = GemAssetItemRow {
        icon: asset_icon(&asset.asset.asset.id),
        title: asset.asset.asset.symbol.clone(),
        title_extra: None,
        subtitle: None,
        subtitle_extra: None,
        trailing: GemAssetItemTrailing::None,
        masks_balance: false,
    };
    match layout {
        GemExploreLayout::Cards => GemAssetItemRow { subtitle: change, ..row },
        GemExploreLayout::Rows => GemAssetItemRow {
            title: asset.asset.asset.name.clone(),
            subtitle: prices.price.map(GemRowText::neutral_number),
            subtitle_extra: change,
            trailing: match asset.market_cap {
                Some(market_cap) => GemAssetItemTrailing::Value {
                    value: GemRowText::number(large_value(market_cap, rate)),
                    extra: None,
                },
                None => GemAssetItemTrailing::None,
            },
            ..row
        },
    }
}

fn market_stats(markets: &ExploreMarkets, rate: &FiatRate) -> Vec<GemExploreStat> {
    vec![
        GemExploreStat {
            metric: MarketMetric::MarketCap,
            content: stat_value(markets.market_cap, markets.market_cap_change_percentage_24h, rate),
        },
        GemExploreStat {
            metric: MarketMetric::FearGreed,
            content: GemExploreStatContent::Gauge {
                index: GemFormattedNumber::count(u64::from(markets.fear_greed_index)),
                progress: f64::from(markets.fear_greed_index.min(FEAR_GREED_MAX)) / f64::from(FEAR_GREED_MAX),
            },
        },
        GemExploreStat {
            metric: MarketMetric::Volume,
            content: stat_value(markets.total_volume_24h, markets.total_volume_change_percentage_24h, rate),
        },
    ]
}

fn stat_value(value: f64, change: f64, rate: &FiatRate) -> GemExploreStatContent {
    GemExploreStatContent::Value {
        value: large_value(value, rate),
        change: GemFormattedNumber {
            tone: GemFormattedNumber::percentage(change, GemPercentageStyle::Signed).tone,
            ..GemFormattedNumber::percentage(change.abs(), GemPercentageStyle::Unsigned)
        },
    }
}

fn large_value(value: f64, rate: &FiatRate) -> GemFormattedNumber {
    GemFormattedNumber::currency(rate.multiplier(value), rate.symbol.clone(), GemCurrencyStyle::Abbreviated)
}

#[cfg(test)]
mod tests {
    use crate::formatted_number::GemValueTone;
    use primitives::{AssetList, Chain, Currency};

    use super::*;
    use crate::models::state::GemLoadState;
    use crate::services::assets::rules::asset_prices;

    const EXPLORE: &str = include_str!("../../../../crates/gem_api/testdata/explore.json");

    fn response() -> ExploreResponse {
        serde_json::from_str(EXPLORE).unwrap()
    }

    fn rate(symbol: Currency, rate: f64) -> FiatRate {
        FiatRate { symbol, rate }
    }

    fn usd_sections() -> Vec<GemExploreSection> {
        let response = response();
        sections(&response, &asset_prices(&assets(&response)), &rate(Currency::USD, 1.0))
    }

    fn items(section: &GemExploreSection) -> Vec<(String, Option<GemRowText>, Option<GemRowText>, GemAssetItemTrailing)> {
        match section {
            GemExploreSection::Assets { items, .. } => items
                .iter()
                .map(|item| (item.row.title.clone(), item.row.subtitle.clone(), item.row.subtitle_extra.clone(), item.row.trailing.clone()))
                .collect(),
            GemExploreSection::Markets { .. } | GemExploreSection::Lists { .. } => vec![],
        }
    }

    #[test]
    fn test_sections_skip_what_this_app_does_not_know() {
        let sections = usd_sections();

        let lists: Vec<(GemExploreList, GemExploreLayout, GemSearchScope)> = sections
            .iter()
            .filter_map(|section| match section {
                GemExploreSection::Assets { list, layout, scope, .. } => Some((list.clone(), *layout, scope.clone())),
                GemExploreSection::Markets { .. } | GemExploreSection::Lists { .. } => None,
            })
            .collect();

        let Some(GemExploreSection::Markets { .. }) = sections.first() else {
            panic!("the markets section comes first");
        };
        assert_eq!(
            lists,
            vec![
                (GemExploreList::Trending, GemExploreLayout::Cards, GemSearchScope::List { id: "trending".to_string() }),
                (GemExploreList::Gainers, GemExploreLayout::Rows, GemSearchScope::List { id: "gainers".to_string() }),
            ]
        );
    }

    #[test]
    fn test_a_list_this_app_has_no_title_for_keeps_the_name_the_server_sent() {
        let section = |id: &str| ExploreAssets {
            id: id.to_string(),
            name: "xStocks".to_string(),
            layout: ExploreLayout::Cards,
            assets: vec![],
        };

        assert_eq!(explore_list(&section("trending_fiat_purchase")), GemExploreList::Popular);
        assert_eq!(explore_list(&section("market_cap")), GemExploreList::MarketCap);
        assert_eq!(explore_list(&section("xstocks")), GemExploreList::Named { name: "xStocks".to_string() });
    }

    #[test]
    fn test_a_lists_section_shows_the_first_three_and_keeps_the_rest_for_the_full_page() {
        let section = |count: u32| {
            lists_section(&ExploreLists {
                lists: (0..count).map(AssetList::mock).collect(),
            })
        };
        let shown = |section: Option<GemExploreSection>| match section {
            Some(GemExploreSection::Lists { lists, rows, has_more }) => Some((lists.len(), rows.into_iter().map(|row| row.subtitle).collect::<Vec<_>>(), has_more)),
            Some(GemExploreSection::Markets { .. } | GemExploreSection::Assets { .. }) | None => None,
        };
        let first = ["0", "1", "2"].map(str::to_string).to_vec();

        assert_eq!(shown(section(0)), None);
        assert_eq!(shown(section(3)), Some((3, first.clone(), false)));
        assert_eq!(shown(section(4)), Some((4, first, true)));
    }

    #[test]
    fn test_an_asset_without_a_stored_price_is_left_out() {
        let response = response();
        let prices: Vec<AssetPrice> = asset_prices(&assets(&response)).into_iter().filter(|price| price.asset_id.chain == Chain::Solana).collect();

        let sections = sections(&response, &prices, &rate(Currency::USD, 1.0));

        assert_eq!(sections.len(), 2, "the gainers list has nothing left to show");
        assert_eq!(items(&sections[1]).iter().map(|item| item.0.clone()).collect::<Vec<_>>(), vec!["SOL".to_string()]);
    }

    #[test]
    fn test_cards_show_the_symbol_and_change_and_rows_the_name_price_and_market_cap() {
        let sections = usd_sections();
        let change = GemRowText::number(GemFormattedNumber::percentage(18.42, GemPercentageStyle::Signed));

        assert_eq!(
            items(&sections[1]),
            vec![
                ("ZEC".to_string(), Some(change.clone()), None, GemAssetItemTrailing::None),
                ("SOL".to_string(), Some(GemRowText::number(GemFormattedNumber::percentage(-1.86, GemPercentageStyle::Signed))), None, GemAssetItemTrailing::None),
            ]
        );
        assert_eq!(
            items(&sections[2]),
            vec![(
                "Zcash".to_string(),
                Some(GemRowText::neutral_number(GemFormattedNumber::currency(895.54, Currency::USD, GemCurrencyStyle::Short))),
                Some(change),
                GemAssetItemTrailing::Value {
                    value: GemRowText::number(GemFormattedNumber::currency(14_600_000_000.0, Currency::USD, GemCurrencyStyle::Abbreviated)),
                    extra: None,
                },
            )]
        );
    }

    #[test]
    fn test_market_stats_convert_the_values_and_show_the_signed_change() {
        let markets = ExploreMarkets {
            market_cap: 3_120_000_000_000.0,
            market_cap_change_percentage_24h: 1.24,
            total_volume_24h: 118_400_000_000.0,
            total_volume_change_percentage_24h: -3.8,
            fear_greed_index: 64,
        };

        let stats = market_stats(&markets, &rate(Currency::EUR, 0.5));

        assert_eq!(
            stats,
            vec![
                GemExploreStat {
                    metric: MarketMetric::MarketCap,
                    content: GemExploreStatContent::Value {
                        value: GemFormattedNumber::currency(1_560_000_000_000.0, Currency::EUR, GemCurrencyStyle::Abbreviated),
                        change: GemFormattedNumber {
                            tone: GemValueTone::Positive,
                            ..GemFormattedNumber::percentage(1.24, GemPercentageStyle::Unsigned)
                        },
                    },
                },
                GemExploreStat {
                    metric: MarketMetric::FearGreed,
                    content: GemExploreStatContent::Gauge {
                        index: GemFormattedNumber::count(64),
                        progress: 0.64,
                    },
                },
                GemExploreStat {
                    metric: MarketMetric::Volume,
                    content: GemExploreStatContent::Value {
                        value: GemFormattedNumber::currency(59_200_000_000.0, Currency::EUR, GemCurrencyStyle::Abbreviated),
                        change: GemFormattedNumber {
                            tone: GemValueTone::Negative,
                            ..GemFormattedNumber::percentage(3.8, GemPercentageStyle::Unsigned)
                        },
                    },
                },
            ]
        );
    }

    #[test]
    fn test_an_asset_in_two_lists_is_saved_once() {
        assert_eq!(assets(&response()).iter().map(|asset| asset.asset.id.chain).collect::<Vec<_>>(), vec![Chain::Zcash, Chain::Solana]);
    }

    #[test]
    fn test_a_failed_refresh_keeps_the_sections_on_screen() {
        let shown = GemExplore {
            state: GemLoadState::Data,
            sections: usd_sections(),
        };
        let error = GemServiceError::Api { msg: "offline".to_string() };

        assert_eq!(refreshed(shown.clone(), Err(error.clone())), shown);
        assert_eq!(
            refreshed(
                GemExplore {
                    state: GemLoadState::Loading,
                    sections: vec![]
                },
                Err(error.clone())
            ),
            GemExplore {
                state: GemLoadState::Error { error },
                sections: vec![]
            }
        );
    }
}
