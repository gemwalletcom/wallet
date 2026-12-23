use std::collections::HashMap;

use primitives::{AssetBasic, AssetId, AssetMarket, AssetPrice, AssetPriceInfo, AssetTag, Currency, ExploreAssetList, ExploreAssets, ExploreLayout, ExploreMarkets, ExploreResponse, ExploreSection, FiatRate};

use super::model::{GemExplore, GemExploreAssetItem, GemExploreLayout, GemExploreList, GemExploreSection, GemExploreStat};
use crate::formatted_number::GemFormattedNumber;
use crate::percentage::GemPercentageStyle;
use crate::precision::GemCurrencyStyle;
use crate::services::assets::icon::asset_icon;
use crate::services::assets::model::{GemAssetItemRow, GemAssetItemTrailing, GemRowText};
use crate::services::assets::rules::price_row;
use crate::services::error::GemServiceError;
use crate::services::price::rules::market_in_currency;
use crate::services::search::GemSearchScope;

const FEAR_GREED_MAX: u32 = 100;

pub(super) fn refreshed(explore: GemExplore, sections: Result<Vec<GemExploreSection>, GemServiceError>) -> GemExplore {
    let load = explore.load().data(sections);
    GemExplore { state: load.state, sections: load.value }
}

pub(super) fn priced_assets(response: &ExploreResponse) -> Vec<AssetBasic> {
    listed_assets(response).into_values().map(|(asset, info)| AssetBasic { price: Some(info.price), ..asset.clone() }).collect()
}

pub(super) fn sections(response: &ExploreResponse, prices: &[AssetPrice], rate: &FiatRate) -> Vec<GemExploreSection> {
    let listed = listed_assets(response);
    let prices: HashMap<&AssetId, &AssetPrice> = prices.iter().map(|price| (&price.asset_id, price)).collect();
    response
        .sections
        .iter()
        .filter_map(|section| match section {
            ExploreSection::Markets(markets) => Some(GemExploreSection::Markets { stats: market_stats(markets, rate) }),
            ExploreSection::Assets(section) => assets_section(section, &listed, &prices, rate),
            ExploreSection::Unknown => None,
        })
        .collect()
}

fn listed_assets(response: &ExploreResponse) -> HashMap<&AssetId, (&AssetBasic, &AssetPriceInfo)> {
    let prices: HashMap<&AssetId, &AssetPriceInfo> = response.prices.iter().map(|info| (&info.asset_id, info)).collect();
    response.assets.iter().filter_map(|asset| prices.get(&asset.asset.id).map(|info| (&asset.asset.id, (asset, *info)))).collect()
}

fn assets_section(section: &ExploreAssets, listed: &HashMap<&AssetId, (&AssetBasic, &AssetPriceInfo)>, prices: &HashMap<&AssetId, &AssetPrice>, rate: &FiatRate) -> Option<GemExploreSection> {
    let list = explore_list(section.list)?;
    let layout = explore_layout(section.layout)?;
    let items: Vec<GemExploreAssetItem> = section
        .asset_ids
        .iter()
        .filter_map(|asset_id| listed.get(asset_id).zip(prices.get(asset_id)))
        .map(|((asset, info), price)| GemExploreAssetItem {
            asset: asset.asset.clone(),
            row: asset_row(asset, price, market_in_currency(info.market.clone(), rate.rate), layout, &rate.symbol),
        })
        .collect();
    (!items.is_empty()).then(|| GemExploreSection::Assets {
        list,
        layout,
        scope: list_scope(list),
        items,
    })
}

fn explore_list(list: ExploreAssetList) -> Option<GemExploreList> {
    match list {
        ExploreAssetList::Trending => Some(GemExploreList::Trending),
        ExploreAssetList::Gainers => Some(GemExploreList::Gainers),
        ExploreAssetList::Unknown => None,
    }
}

fn explore_layout(layout: ExploreLayout) -> Option<GemExploreLayout> {
    match layout {
        ExploreLayout::Cards => Some(GemExploreLayout::Cards),
        ExploreLayout::Rows => Some(GemExploreLayout::Rows),
        ExploreLayout::Unknown => None,
    }
}

fn list_scope(list: GemExploreList) -> GemSearchScope {
    let tag = match list {
        GemExploreList::Trending => AssetTag::Trending,
        GemExploreList::Gainers => AssetTag::Gainers,
    };
    GemSearchScope::List { id: tag.as_ref().to_string() }
}

fn asset_row(asset: &AssetBasic, price: &AssetPrice, market: AssetMarket, layout: GemExploreLayout, currency: &Currency) -> GemAssetItemRow {
    let prices = price_row(Some(price.price), Some(price.price_change_percentage_24h), currency.clone(), GemCurrencyStyle::Short);
    let icon = asset_icon(&asset.asset.id);
    match layout {
        GemExploreLayout::Cards => GemAssetItemRow {
            icon,
            title: asset.asset.symbol.clone(),
            title_extra: None,
            subtitle: prices.change.map(GemRowText::number),
            subtitle_extra: None,
            trailing: GemAssetItemTrailing::None,
            masks_balance: false,
        },
        GemExploreLayout::Rows => GemAssetItemRow {
            icon,
            title: asset.asset.name.clone(),
            title_extra: None,
            subtitle: prices.price.map(GemRowText::neutral_number),
            subtitle_extra: prices.change.map(GemRowText::number),
            trailing: match market.market_cap {
                Some(market_cap) => GemAssetItemTrailing::Value {
                    value: GemRowText::number(large_value(market_cap, currency)),
                    extra: None,
                },
                None => GemAssetItemTrailing::None,
            },
            masks_balance: false,
        },
    }
}

fn market_stats(markets: &ExploreMarkets, rate: &FiatRate) -> Vec<GemExploreStat> {
    vec![
        GemExploreStat::MarketCap {
            value: large_value(rate.multiplier(markets.market_cap), &rate.symbol),
            change: change(markets.market_cap_change_percentage_24h),
        },
        GemExploreStat::FearGreed {
            index: GemFormattedNumber::count(u64::from(markets.fear_greed_index)),
            progress: f64::from(markets.fear_greed_index.min(FEAR_GREED_MAX)) / f64::from(FEAR_GREED_MAX),
        },
        GemExploreStat::Volume {
            value: large_value(rate.multiplier(markets.total_volume_24h), &rate.symbol),
            change: change(markets.total_volume_change_percentage_24h),
        },
    ]
}

fn large_value(value: f64, currency: &Currency) -> GemFormattedNumber {
    GemFormattedNumber::currency(value, currency.clone(), GemCurrencyStyle::Abbreviated)
}

fn change(value: f64) -> GemFormattedNumber {
    GemFormattedNumber {
        tone: GemFormattedNumber::percentage(value, GemPercentageStyle::Signed).tone,
        ..GemFormattedNumber::percentage(value.abs(), GemPercentageStyle::Unsigned)
    }
}

#[cfg(test)]
mod tests {
    use crate::formatted_number::GemValueTone;
    use crate::models::state::GemLoadState;

    use super::*;

    const EXPLORE: &str = include_str!("../../../../crates/gem_api/testdata/explore.json");

    fn response() -> ExploreResponse {
        serde_json::from_str(EXPLORE).unwrap()
    }

    fn rate(symbol: Currency, rate: f64) -> FiatRate {
        FiatRate { symbol, rate }
    }

    fn stored_prices(response: &ExploreResponse) -> Vec<AssetPrice> {
        response.prices.iter().map(AssetPriceInfo::as_asset_price_primitive).collect()
    }

    fn usd_sections() -> Vec<GemExploreSection> {
        let response = response();
        sections(&response, &stored_prices(&response), &rate(Currency::USD, 1.0))
    }

    fn items(section: &GemExploreSection) -> Vec<(String, Option<GemRowText>, Option<GemRowText>, GemAssetItemTrailing)> {
        match section {
            GemExploreSection::Assets { items, .. } => items
                .iter()
                .map(|item| (item.row.title.clone(), item.row.subtitle.clone(), item.row.subtitle_extra.clone(), item.row.trailing.clone()))
                .collect(),
            GemExploreSection::Markets { .. } => vec![],
        }
    }

    #[test]
    fn test_sections_skip_what_this_app_does_not_know_or_cannot_price() {
        let sections = usd_sections();

        let lists: Vec<(GemExploreList, GemExploreLayout, GemSearchScope)> = sections
            .iter()
            .filter_map(|section| match section {
                GemExploreSection::Assets { list, layout, scope, .. } => Some((*list, *layout, scope.clone())),
                GemExploreSection::Markets { .. } => None,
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
        assert_eq!(
            items(&sections[2]).iter().map(|item| item.0.clone()).collect::<Vec<_>>(),
            vec!["Zcash".to_string()],
            "bitcoin has no asset or price, so it is left out"
        );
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
    fn test_market_stats_show_the_change_as_a_toned_magnitude() {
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
                GemExploreStat::MarketCap {
                    value: GemFormattedNumber::currency(1_560_000_000_000.0, Currency::EUR, GemCurrencyStyle::Abbreviated),
                    change: GemFormattedNumber {
                        tone: GemValueTone::Positive,
                        ..GemFormattedNumber::percentage(1.24, GemPercentageStyle::Unsigned)
                    },
                },
                GemExploreStat::FearGreed {
                    index: GemFormattedNumber::count(64),
                    progress: 0.64,
                },
                GemExploreStat::Volume {
                    value: GemFormattedNumber::currency(59_200_000_000.0, Currency::EUR, GemCurrencyStyle::Abbreviated),
                    change: GemFormattedNumber {
                        tone: GemValueTone::Negative,
                        ..GemFormattedNumber::percentage(3.8, GemPercentageStyle::Unsigned)
                    },
                },
            ]
        );
    }

    #[test]
    fn test_priced_assets_carry_their_price() {
        let assets: HashMap<String, Option<f64>> = priced_assets(&response()).iter().map(|asset| (asset.asset.id.to_string(), asset.price.map(|price| price.price))).collect();

        assert_eq!(assets, HashMap::from([("zcash".to_string(), Some(895.54)), ("solana".to_string(), Some(142.1))]));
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
