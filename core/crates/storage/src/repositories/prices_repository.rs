use std::collections::{HashMap, HashSet};
use std::time::Duration;

use diesel::prelude::*;
use diesel::sql_types::{Nullable, SingleValue, SqlType};
use diesel::upsert::excluded;
use primitives::price_provider::{primary_price, ranked_prices};
use primitives::{AssetBasic, AssetId, AssetMarket, AssetPriceInfo, ChartTimeframe, DateTime, PriceData, PriceId, PriceProvider};

use crate::error::ResourceName;
use crate::models::min_max::MinMax;
use crate::models::{ChartRow, PriceAssetRow, PriceRow, price::NewPriceRow, price::PricesChangeset};
use crate::repositories::assets_repository::{all_asset_ids, asset_ids_updated_since, asset_rows};
use crate::repositories::charts_repository::{ChartResult, aggregate_chart_rows, chart_extremes, chart_price_at, insert_chart_rows};
use crate::repositories::prices_providers_repository::PricesProvidersRepository;
use crate::repositories::{Condition, QueryFilter, matching};
use crate::sql_types::{DateTimeRow, PriceProviderRow};
use crate::{DatabaseClient, DatabaseError, DieselResultExt};

diesel::define_sql_function! {
    fn coalesce<T: SqlType + SingleValue>(a: Nullable<T>, b: Nullable<T>) -> Nullable<T>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetsWithPricesFilter {
    UpdatedSince(DateTime),
}

#[derive(Debug, Clone)]
pub enum PriceFilter {
    Provider(PriceProvider),
    UpdatedBefore(DateTime),
    Ids(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceAsset {
    pub asset_id: AssetId,
    pub price_id: PriceId,
}

#[derive(Debug, Clone)]
pub struct AssetWithMarket {
    pub asset: AssetBasic,
    pub market: Option<AssetMarket>,
}

#[derive(Debug, Clone)]
pub enum PriceUpdate {
    AllTimeHigh { value: f64, date: Option<DateTime> },
    AllTimeLow { value: f64, date: Option<DateTime> },
}

pub trait PricesRepository {
    fn add_prices(&mut self, values: Vec<PriceData>) -> Result<usize, DatabaseError>;
    fn set_prices(&mut self, prices: Vec<PriceData>) -> Result<Vec<AssetId>, DatabaseError>;
    fn set_prices_assets(&mut self, values: Vec<PriceAsset>) -> Result<usize, DatabaseError>;
    fn get_prices_by_filter(&mut self, filters: Vec<PriceFilter>) -> Result<Vec<PriceData>, DatabaseError>;
    fn get_prices_asset_ids(&mut self) -> Result<Vec<AssetId>, DatabaseError>;
    fn get_prices_assets_by_provider(&mut self, provider: PriceProvider) -> Result<Vec<PriceAsset>, DatabaseError>;
    fn get_primary_price_key(&mut self, asset_id: &AssetId, max_age: Duration) -> Result<PriceId, DatabaseError>;
    fn get_primary_prices(&mut self, asset_ids: &[AssetId], max_age: Duration) -> Result<Vec<(AssetId, PriceData)>, DatabaseError>;
    fn get_price_infos(&mut self, asset_ids: &[AssetId]) -> Result<Vec<AssetPriceInfo>, DatabaseError>;
    fn get_prices_for_asset(&mut self, asset_id: &AssetId) -> Result<Vec<PriceData>, DatabaseError>;
    fn get_price_at(&mut self, asset_id: &AssetId, at: DateTime) -> Result<Option<ChartResult>, DatabaseError>;
    fn get_prices_assets_for_price_ids(&mut self, ids: Vec<String>) -> Result<Vec<PriceAsset>, DatabaseError>;
    fn delete_prices(&mut self, ids: Vec<String>) -> Result<usize, DatabaseError>;
    fn get_assets_markets(&mut self, filters: Vec<AssetsWithPricesFilter>, max_age: Duration) -> Result<Vec<AssetWithMarket>, DatabaseError>;
    fn update_prices(&mut self, filters: Vec<PriceFilter>, updates: Vec<PriceUpdate>) -> Result<usize, DatabaseError>;
    fn update_extremes_for_price(&mut self, price_id: &str) -> Result<usize, DatabaseError>;
}

fn prices_for_asset_ids(client: &mut DatabaseClient, asset_ids: &[String]) -> Result<Vec<(AssetId, PriceRow)>, diesel::result::Error> {
    use crate::schema::{prices, prices_assets};

    prices_assets::table
        .inner_join(prices::table.on(prices_assets::price_id.eq(prices::id)))
        .filter(prices_assets::asset_id.eq_any(asset_ids))
        .select((prices_assets::asset_id, PriceRow::as_select()))
        .load::<(crate::sql_types::AssetId, PriceRow)>(&mut client.connection)
        .map(|rows| rows.into_iter().map(|(id, row)| (id.0, row)).collect())
}

fn price_row(client: &mut DatabaseClient, price_id: &str) -> Result<PriceRow, diesel::result::Error> {
    use crate::schema::prices::dsl::*;
    prices.filter(id.eq(price_id)).select(PriceRow::as_select()).first(&mut client.connection)
}

fn price_asset_ids_updated_since(client: &mut DatabaseClient, since: DateTime) -> Result<Vec<String>, diesel::result::Error> {
    use crate::schema::{prices, prices_assets};

    prices_assets::table
        .inner_join(prices::table.on(prices_assets::price_id.eq(prices::id)))
        .filter(prices::last_updated_at.gt(DateTimeRow::from(since)))
        .select(prices_assets::asset_id)
        .load::<crate::sql_types::AssetId>(&mut client.connection)
        .map(|ids| ids.into_iter().map(|id| id.0.to_string()).collect())
}

fn price_asset(row: PriceAssetRow) -> PriceAsset {
    PriceAsset {
        asset_id: row.asset_id.0,
        price_id: row.price_id.0,
    }
}

fn price_assets_for_price_ids(client: &mut DatabaseClient, ids: Vec<String>) -> Result<Vec<PriceAssetRow>, diesel::result::Error> {
    use crate::schema::prices_assets::dsl::*;
    prices_assets.filter(price_id.eq_any(ids)).select(PriceAssetRow::as_select()).load(&mut client.connection)
}

impl QueryFilter<crate::schema::prices::table> for PriceFilter {
    fn condition(self) -> Condition<crate::schema::prices::table> {
        use crate::schema::prices::dsl::*;
        match self {
            PriceFilter::Provider(value) => Box::new(provider.eq(PriceProviderRow::from(value))),
            PriceFilter::UpdatedBefore(time) => Box::new(last_updated_at.lt(DateTimeRow::from(time)).or(last_updated_at.is_null())),
            PriceFilter::Ids(ids) => Box::new(id.eq_any(ids)),
        }
    }
}

fn prices_by_filter(client: &mut DatabaseClient, filters: Vec<PriceFilter>) -> Result<Vec<PriceRow>, diesel::result::Error> {
    use crate::schema::prices::dsl::*;
    prices.filter(matching(filters)).order(market_cap_rank.asc().nulls_last()).select(PriceRow::as_select()).load(&mut client.connection)
}

pub(crate) fn primary_price_rows(client: &mut DatabaseClient, asset_ids: &[AssetId], max_age: Duration) -> Result<Vec<(AssetId, PriceRow)>, DatabaseError> {
    if asset_ids.is_empty() {
        return Ok(vec![]);
    }
    let providers = client.get_prices_providers()?;
    let string_ids: Vec<String> = asset_ids.iter().map(ToString::to_string).collect();
    let mut rows_by_asset: HashMap<AssetId, Vec<PriceRow>> = prices_for_asset_ids(client, &string_ids)?.into_iter().fold(HashMap::new(), |mut acc, (id, row)| {
        acc.entry(id).or_default().push(row);
        acc
    });
    Ok(asset_ids
        .iter()
        .filter_map(|asset_id| {
            let rows = rows_by_asset.remove(asset_id)?;
            let row = primary_price(&providers, &rows, max_age, PriceRow::as_primitive)?.clone();
            Some((asset_id.clone(), row))
        })
        .collect())
}

fn upsert_prices(client: &mut DatabaseClient, mut values: Vec<PriceRow>) -> Result<Vec<PriceRow>, diesel::result::Error> {
    use crate::schema::prices::dsl::*;
    use diesel::query_dsl::methods::FilterDsl;
    values.sort_by_cached_key(|row| row.id.to_string());
    diesel::insert_into(prices)
        .values(&values)
        .on_conflict(id)
        .do_update()
        .set((
            price.eq(excluded(price)),
            price_change_percentage_24h.eq(coalesce(excluded(price_change_percentage_24h), price_change_percentage_24h)),
            market_cap.eq(excluded(market_cap)),
            market_cap_fdv.eq(excluded(market_cap_fdv)),
            market_cap_rank.eq(excluded(market_cap_rank)),
            total_volume.eq(excluded(total_volume)),
            circulating_supply.eq(excluded(circulating_supply)),
            total_supply.eq(excluded(total_supply)),
            max_supply.eq(excluded(max_supply)),
            last_updated_at.eq(excluded(last_updated_at)),
        ))
        .filter(last_updated_at.ne(excluded(last_updated_at)))
        .returning(PriceRow::as_returning())
        .get_results(&mut client.connection)
}

impl PricesRepository for DatabaseClient {
    fn add_prices(&mut self, mut values: Vec<PriceData>) -> Result<usize, DatabaseError> {
        use crate::schema::prices::dsl::*;
        if values.is_empty() {
            return Ok(0);
        }
        values.sort_by_cached_key(|value| value.id.to_string());
        let values = values.into_iter().map(NewPriceRow::from_price_data).collect::<Vec<_>>();
        Ok(diesel::insert_into(prices).values(&values).on_conflict_do_nothing().execute(&mut self.connection)?)
    }

    fn set_prices_assets(&mut self, mut values: Vec<PriceAsset>) -> Result<usize, DatabaseError> {
        use crate::schema::prices_assets::dsl::*;
        use diesel::query_dsl::methods::FilterDsl;

        if values.is_empty() {
            return Ok(0);
        }
        values.sort_by_cached_key(|value| (value.asset_id.clone(), value.price_id.to_string()));
        let values = values.into_iter().map(|value| PriceAssetRow::new(value.asset_id, value.price_id)).collect::<Vec<_>>();
        Ok(diesel::insert_into(prices_assets)
            .values(&values)
            .on_conflict((asset_id, provider))
            .do_update()
            .set(price_id.eq(excluded(price_id)))
            .filter(price_id.ne(excluded(price_id)))
            .execute(&mut self.connection)?)
    }

    fn get_prices_by_filter(&mut self, filters: Vec<PriceFilter>) -> Result<Vec<PriceData>, DatabaseError> {
        Ok(prices_by_filter(self, filters)?.iter().map(PriceRow::as_price_data).collect())
    }

    fn get_prices_asset_ids(&mut self) -> Result<Vec<AssetId>, DatabaseError> {
        use crate::schema::prices_assets::dsl::*;
        let ids: Vec<String> = prices_assets.select(asset_id).load(&mut self.connection)?;
        Ok(ids.into_iter().filter_map(|value| AssetId::new(&value)).collect())
    }

    fn get_prices_assets_by_provider(&mut self, price_provider: PriceProvider) -> Result<Vec<PriceAsset>, DatabaseError> {
        use crate::schema::prices_assets::dsl::*;
        let rows = prices_assets.filter(provider.eq(PriceProviderRow::from(price_provider))).select(PriceAssetRow::as_select()).load(&mut self.connection)?;
        Ok(rows.into_iter().map(price_asset).collect())
    }

    fn get_primary_price_key(&mut self, asset_id: &AssetId, max_age: Duration) -> Result<PriceId, DatabaseError> {
        let providers = self.get_prices_providers()?;
        let rows = prices_for_asset_ids(self, &[asset_id.to_string()])?.into_iter().map(|(_, row)| row).collect::<Vec<_>>();
        Ok(primary_price(&providers, &rows, max_age, PriceRow::as_primitive)
            .ok_or_else(|| DatabaseError::not_found(PriceRow::RESOURCE_NAME, asset_id.to_string()))?
            .id
            .0
            .clone())
    }

    fn get_primary_prices(&mut self, asset_ids: &[AssetId], max_age: Duration) -> Result<Vec<(AssetId, PriceData)>, DatabaseError> {
        Ok(primary_price_rows(self, asset_ids, max_age)?.into_iter().map(|(asset_id, row)| (asset_id, row.as_price_data())).collect())
    }

    fn get_price_infos(&mut self, asset_ids: &[AssetId]) -> Result<Vec<AssetPriceInfo>, DatabaseError> {
        let ids: Vec<String> = asset_ids.iter().map(ToString::to_string).collect();
        Ok(prices_for_asset_ids(self, &ids)?.into_iter().map(|(asset_id, price)| price.as_price_asset_info(asset_id)).collect())
    }

    fn get_prices_for_asset(&mut self, asset_id: &AssetId) -> Result<Vec<PriceData>, DatabaseError> {
        Ok(prices_for_asset_ids(self, &[asset_id.to_string()])?.into_iter().map(|(_, row)| row.as_price_data()).collect())
    }

    fn get_price_at(&mut self, asset_id: &AssetId, at: DateTime) -> Result<Option<ChartResult>, DatabaseError> {
        let providers = self.get_prices_providers()?;
        let rows = prices_for_asset_ids(self, &[asset_id.to_string()])?.into_iter().map(|(_, row)| row).collect::<Vec<_>>();
        let Some(row) = ranked_prices(&providers, &rows, PriceRow::provider_value).into_iter().next() else {
            return Ok(None);
        };
        Ok(chart_price_at(self, &row.id.to_string(), at)?)
    }

    fn get_prices_assets_for_price_ids(&mut self, ids: Vec<String>) -> Result<Vec<PriceAsset>, DatabaseError> {
        Ok(price_assets_for_price_ids(self, ids)?.into_iter().map(price_asset).collect())
    }

    fn delete_prices(&mut self, ids: Vec<String>) -> Result<usize, DatabaseError> {
        use crate::schema::prices::dsl::*;
        if ids.is_empty() {
            return Ok(0);
        }
        Ok(diesel::delete(prices.filter(id.eq_any(ids))).execute(&mut self.connection)?)
    }

    fn update_prices(&mut self, filters: Vec<PriceFilter>, updates: Vec<PriceUpdate>) -> Result<usize, DatabaseError> {
        if updates.is_empty() {
            return Ok(0);
        }
        let changeset = PricesChangeset::from_updates(updates);
        use crate::schema::prices::dsl::*;
        Ok(diesel::update(prices.filter(matching(filters))).set(&changeset).execute(&mut self.connection)?)
    }

    fn update_extremes_for_price(&mut self, price_id: &str) -> Result<usize, DatabaseError> {
        let row = price_row(self, price_id).or_not_found(price_id.to_string())?;
        let timeframes = [ChartTimeframe::Raw, ChartTimeframe::Hourly, ChartTimeframe::Daily];
        let extremes: Vec<MinMax<f64>> = timeframes.into_iter().map(|tf| chart_extremes(self, price_id, tf)).collect::<Result<_, _>>()?;
        let combined = MinMax {
            max: extremes.iter().filter_map(|e| e.max).max_by(|a, b| a.value.total_cmp(&b.value)),
            min: extremes.iter().filter_map(|e| e.min).min_by(|a, b| a.value.total_cmp(&b.value)),
        };
        let updates = row.merge_extremes_from_charts(combined);
        self.update_prices(vec![PriceFilter::Ids(vec![price_id.to_string()])], updates)
    }

    fn set_prices(&mut self, prices: Vec<PriceData>) -> Result<Vec<AssetId>, DatabaseError> {
        if prices.is_empty() {
            return Ok(vec![]);
        }
        self.transaction(move |client| {
            let prices: Vec<PriceRow> = prices.into_iter().map(PriceRow::from_price_data).collect();
            let price_ids: Vec<String> = prices.iter().map(|p| p.id.to_string()).collect();
            let mappings = price_assets_for_price_ids(client, price_ids)?;
            let mapped_ids: HashSet<String> = mappings.iter().map(|m| m.price_id.to_string()).collect();
            let to_store: Vec<PriceRow> = prices.into_iter().filter(|p| mapped_ids.contains(&p.id.to_string())).collect();
            if to_store.is_empty() {
                return Ok(vec![]);
            }
            let incoming_by_id: HashMap<String, PriceRow> = to_store.iter().cloned().map(|p| (p.id.to_string(), p)).collect();
            let changed_prices = upsert_prices(client, to_store)?;

            let extreme_updates: Vec<(String, Vec<PriceUpdate>)> = changed_prices
                .iter()
                .filter_map(|price| {
                    let id = price.id.to_string();
                    let updates = price.merge_extremes(incoming_by_id.get(&id));
                    (!updates.is_empty()).then_some((id, updates))
                })
                .collect();
            for (id, updates) in extreme_updates {
                client.update_prices(vec![PriceFilter::Ids(vec![id])], updates)?;
            }

            let chart_updates: Vec<(String, DateTime)> = changed_prices.iter().map(|price| (price.id.to_string(), price.last_updated_at.into())).collect();
            let charts: Vec<ChartRow> = changed_prices.into_iter().map(ChartRow::from_price).collect();
            insert_chart_rows(client, ChartTimeframe::Raw, charts)?;
            aggregate_chart_rows(client, chart_updates)?;

            Ok(mappings.into_iter().map(|m| m.asset_id.0).collect::<HashSet<_>>().into_iter().collect())
        })
    }

    fn get_assets_markets(&mut self, filters: Vec<AssetsWithPricesFilter>, max_age: Duration) -> Result<Vec<AssetWithMarket>, DatabaseError> {
        let mut since = None;
        for filter in filters {
            match filter {
                AssetsWithPricesFilter::UpdatedSince(value) => since = Some(value),
            }
        }

        let asset_ids = match since {
            Some(value) => {
                let mut asset_ids = asset_ids_updated_since(self, value)?;
                asset_ids.extend(price_asset_ids_updated_since(self, value)?);
                asset_ids.sort();
                asset_ids.dedup();
                asset_ids
            }
            None => all_asset_ids(self)?,
        };

        if asset_ids.is_empty() {
            return Ok(vec![]);
        }

        let providers = self.get_prices_providers()?;
        let assets = asset_rows(self, asset_ids)?;
        let mut prices_by_asset: HashMap<AssetId, Vec<PriceRow>> = prices_for_asset_ids(self, &assets.iter().map(|a| a.id.clone()).collect::<Vec<_>>())?
            .into_iter()
            .fold(HashMap::new(), |mut acc, (asset_id, row)| {
                acc.entry(asset_id).or_default().push(row);
                acc
            });

        Ok(assets
            .into_iter()
            .map(|asset| {
                let rows = prices_by_asset.remove(&asset.as_asset_id()).unwrap_or_default();
                let market = primary_price(&providers, &rows, max_age, PriceRow::as_primitive).map(PriceRow::as_market_primitive);
                AssetWithMarket { asset: asset.as_basic_primitive(), market }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{HOUR, PriceProviderConfig};

    #[test]
    fn test_primary_price() {
        let providers = vec![
            PriceProviderConfig {
                provider: PriceProvider::Coingecko,
                enabled: true,
                priority: 0,
            },
            PriceProviderConfig {
                provider: PriceProvider::Jupiter,
                enabled: true,
                priority: 2,
            },
            PriceProviderConfig {
                provider: PriceProvider::Pyth,
                enabled: false,
                priority: 1,
            },
        ];
        let max_age = HOUR;

        let fresh = vec![
            PriceRow {
                market_cap: Some(600.0),
                circulating_supply: Some(300.0),
                ..PriceRow::mock_with_age(PriceProvider::Coingecko, 60)
            },
            PriceRow {
                market_cap: Some(3_000.0),
                circulating_supply: Some(1_000.0),
                ..PriceRow::mock_with_age(PriceProvider::Jupiter, 60)
            },
        ];
        let primary = primary_price(&providers, &fresh, max_age, PriceRow::as_primitive).unwrap();
        assert_eq!(primary.provider.0, PriceProvider::Coingecko);
        assert_eq!(primary.as_market_primitive().market_cap, Some(600.0));
        assert_eq!(primary.as_market_primitive().circulating_supply, Some(300.0));

        let stale_primary = vec![PriceRow::mock_with_age(PriceProvider::Coingecko, 7200), PriceRow::mock_with_age(PriceProvider::Jupiter, 60)];
        assert_eq!(primary_price(&providers, &stale_primary, max_age, PriceRow::as_primitive).unwrap().provider.0, PriceProvider::Jupiter);

        let only_disabled = vec![PriceRow::mock_with_age(PriceProvider::Pyth, 60)];
        assert!(primary_price(&providers, &only_disabled, max_age, PriceRow::as_primitive).is_none());

        assert!(primary_price(&providers, &[], max_age, PriceRow::as_primitive).is_none());

        let custom_priorities = vec![
            PriceProviderConfig {
                provider: PriceProvider::Coingecko,
                enabled: true,
                priority: 10,
            },
            PriceProviderConfig {
                provider: PriceProvider::Jupiter,
                enabled: true,
                priority: 0,
            },
        ];
        assert_eq!(primary_price(&custom_priorities, &fresh, max_age, PriceRow::as_primitive).unwrap().provider.0, PriceProvider::Jupiter);
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use std::time::Duration;

    use primitives::{Asset, AssetId, AssetType, Chain, ChartTimeframe, DateTime, HOUR, PriceData, PriceId, PriceProvider};

    use super::upsert_prices;
    use crate::models::PriceRow;
    use crate::repositories::charts_repository::chart_extremes;
    use crate::{AssetsRepository, ChainsRepository, ChartsRepository, Database, DatabaseError, PriceAsset, PricesProvidersRepository, PricesRepository};

    fn price_at(provider_price_id: &str, price: f64, last_updated_at: DateTime) -> PriceData {
        let id = PriceId::new(PriceProvider::Coingecko, provider_price_id.to_string());
        PriceData {
            id: id.clone(),
            provider_price_id: id.provider_price_id,
            price,
            last_updated_at,
            ..PriceData::mock()
        }
    }

    #[tokio::test]
    async fn test_upsert_prices() {
        let updated_at = DateTime::now();
        let rows = |ids: &[&str], updated_at: DateTime| ids.iter().map(|id| PriceRow::from_price_data(price_at(id, 1.0, updated_at))).collect::<Vec<_>>();
        let batches = [
            rows(&["order-c", "order-a", "order-b"], updated_at),
            rows(&["order-c", "order-a", "order-b"], updated_at),
            [rows(&["order-c"], updated_at + HOUR), rows(&["order-b"], updated_at), rows(&["order-a"], updated_at + HOUR)].concat(),
        ];

        let written = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_prices_providers(vec![PriceProvider::Coingecko])?;
                batches
                    .into_iter()
                    .map(|batch| Ok(upsert_prices(client, batch)?.into_iter().map(|row| row.id.provider_price_id.clone()).collect::<Vec<_>>()))
                    .collect::<Result<Vec<_>, DatabaseError>>()
            })
            .await
            .unwrap();

        assert_eq!(
            written,
            vec![vec!["order-a", "order-b", "order-c"], vec![], vec!["order-a", "order-c"]],
            "rows are written in id order and only when the provider has a newer price"
        );
    }

    #[tokio::test]
    async fn test_set_prices() {
        let asset = Asset::from_chain(Chain::Ethereum);
        let hour = DateTime::now().truncated(HOUR);
        let point = move |price: f64, minute: u64| price_at("chart-test", price, hour + Duration::from_mins(minute));
        let price_id = point(10.0, 1).id;

        let averages = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![asset.as_basic_primitive()])?;
                client.add_prices_providers(vec![PriceProvider::Coingecko])?;
                client.add_prices(vec![point(10.0, 0)])?;
                client.set_prices_assets(vec![PriceAsset {
                    asset_id: asset.id.clone(),
                    price_id: price_id.clone(),
                }])?;
                let mut averages = |prices: Vec<PriceData>| -> Result<_, DatabaseError> {
                    for price in prices {
                        assert_eq!(client.set_prices(vec![price])?, vec![asset.id.clone()]);
                    }
                    let averages = [ChartTimeframe::Hourly, ChartTimeframe::Daily]
                        .into_iter()
                        .map(|timeframe| Ok(chart_extremes(client, &price_id.to_string(), timeframe)?.max.map(|point| point.value)))
                        .collect::<Result<Vec<_>, DatabaseError>>()?;
                    client.delete_charts(ChartTimeframe::Hourly, hour + HOUR)?;
                    client.delete_charts(ChartTimeframe::Daily, hour + HOUR)?;
                    Ok(averages)
                };
                Ok(vec![averages(vec![point(10.0, 1), point(20.0, 2)])?, averages(vec![point(20.0, 2)])?, averages(vec![point(30.0, 3)])?])
            })
            .await
            .unwrap();

        assert_eq!(
            averages,
            vec![vec![Some(15.0), Some(15.0)], vec![None, None], vec![Some(20.0), Some(20.0)]],
            "a new price recalculates its hour and day, a repeated one writes nothing"
        );
    }

    #[tokio::test]
    async fn test_get_price_infos() {
        let database = Database::mock();
        let asset_id = AssetId::from_token(Chain::Ethereum, "0xpricetest");
        let coingecko_id = PriceId::new(PriceProvider::Coingecko, "price-test".to_string());
        let coingecko = PriceData {
            id: coingecko_id.clone(),
            provider_price_id: coingecko_id.provider_price_id.clone(),
            price: 42.0,
            price_change_percentage_24h: Some(5.0),
            market_cap: Some(12_600.0),
            circulating_supply: Some(300.0),
            last_updated_at: DateTime::now(),
            ..PriceData::mock()
        };
        let jupiter_id = PriceId::new(PriceProvider::Jupiter, "price-test".to_string());
        let jupiter = PriceData {
            id: jupiter_id.clone(),
            provider: PriceProvider::Jupiter,
            provider_price_id: jupiter_id.provider_price_id.clone(),
            price: 41.0,
            market_cap: Some(41_000.0),
            circulating_supply: Some(1_000.0),
            last_updated_at: DateTime::now(),
            ..PriceData::mock()
        };
        let requested = asset_id.clone();
        let mut infos = database
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::new(requested.clone(), "Price Test".to_string(), "PT".to_string(), 18, AssetType::ERC20).as_basic_primitive()])?;
                client.add_prices_providers(vec![PriceProvider::Coingecko, PriceProvider::Jupiter])?;
                client.add_prices(vec![coingecko, jupiter])?;
                client.set_prices_assets(vec![
                    PriceAsset {
                        asset_id: requested.clone(),
                        price_id: coingecko_id,
                    },
                    PriceAsset {
                        asset_id: requested.clone(),
                        price_id: jupiter_id,
                    },
                ])?;
                client.get_price_infos(&[requested])
            })
            .await
            .unwrap();

        infos.sort_by_key(|info| info.price.provider.priority());
        assert_eq!(infos.len(), 2);
        assert_eq!(infos[0].asset_id, asset_id);
        assert_eq!(infos[0].price.price, 42.0);
        assert_eq!(infos[0].price.price_change_percentage_24h, 5.0);
        assert_eq!(infos[0].price.provider, PriceProvider::Coingecko);
        assert_eq!(infos[0].market.market_cap, Some(12_600.0));
        assert_eq!(infos[0].market.circulating_supply, Some(300.0));
        assert_eq!(infos[1].asset_id, asset_id);
        assert_eq!(infos[1].price.price, 41.0);
        assert_eq!(infos[1].price.provider, PriceProvider::Jupiter);
        assert_eq!(infos[1].market.market_cap, Some(41_000.0));
    }
}
