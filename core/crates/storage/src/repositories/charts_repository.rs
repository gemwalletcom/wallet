use std::collections::BTreeSet;
use std::time::Duration;

use diesel::dsl::{avg, sql};
use diesel::prelude::*;
use diesel::sql_types::Timestamp;
use diesel::upsert::excluded;
use primitives::{ChartPeriod, ChartTimeframe, DAY, DateTime, HOUR};

use crate::models::ChartRow;
use crate::models::min_max::{DataPoint, MinMax};
use crate::sql_types::DateTimeRow;
use crate::{DatabaseClient, DatabaseError};

pub type ChartResult = (DateTime, f64);

fn chart_result((date, price): (DateTimeRow, f64)) -> ChartResult {
    (date.into(), price)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartPoint {
    pub price_id: String,
    pub price: f64,
    pub created_at: DateTime,
}

#[derive(Debug, Clone)]
pub enum ChartFilter {
    CreatedBefore(DateTime),
    CreatedAfter(DateTime),
    PriceIds(Vec<String>),
}

macro_rules! in_chart_table {
    ($timeframe:expr, $chart:ident => $query:expr) => {
        match $timeframe {
            ChartTimeframe::Raw => {
                use crate::schema::charts as $chart;
                $query
            }
            ChartTimeframe::Hourly => {
                use crate::schema::charts_hourly as $chart;
                $query
            }
            ChartTimeframe::Daily => {
                use crate::schema::charts_daily as $chart;
                $query
            }
        }
    };
}

pub(crate) fn insert_chart_rows(client: &mut DatabaseClient, timeframe: ChartTimeframe, values: Vec<ChartRow>) -> Result<usize, diesel::result::Error> {
    in_chart_table!(timeframe, chart => {
        let rows = values
            .into_iter()
            .map(|row| (chart::price_id.eq(row.price_id), chart::price.eq(row.price), chart::created_at.eq(row.created_at)))
            .collect::<Vec<_>>();
        diesel::insert_into(chart::table).values(rows).on_conflict_do_nothing().execute(&mut client.connection)
    })
}

fn price_ids_by_start(points: &[(String, DateTime)], duration: Duration) -> Vec<(DateTime, Vec<&str>)> {
    let starts = points.iter().map(|(_, created_at)| created_at.truncated(duration)).collect::<BTreeSet<_>>();
    let price_ids = |start: DateTime| points.iter().filter(|(_, created_at)| created_at.truncated(duration) == start).map(|(price_id, _)| price_id.as_str()).collect();
    starts.into_iter().map(|start| (start, price_ids(start))).collect()
}

macro_rules! set_averages {
    ($client:expr, $points:expr, $source:ident, $target:ident, $duration:expr) => {
        for (start, price_ids) in price_ids_by_start($points, $duration) {
            let is_in_period = $source::created_at.ge(DateTimeRow::from(start)).and($source::created_at.lt(DateTimeRow::from(start + $duration)));
            let averages = QueryDsl::filter($source::table, $source::price_id.eq_any(price_ids).and(is_in_period)).group_by($source::price_id).select((
                $source::price_id,
                DateTimeRow::from(start).into_sql::<Timestamp>(),
                avg($source::price).assume_not_null(),
            ));
            diesel::insert_into($target::table)
                .values(averages)
                .into_columns(($target::price_id, $target::created_at, $target::price))
                .on_conflict(($target::price_id, $target::created_at))
                .do_update()
                .set($target::price.eq(excluded($target::price)))
                .filter($target::price.ne(excluded($target::price)))
                .execute(&mut $client.connection)?;
        }
    };
}

pub(crate) fn set_chart_averages(client: &mut DatabaseClient, points: &[(String, DateTime)]) -> Result<(), diesel::result::Error> {
    use crate::schema::{charts, charts_daily, charts_hourly};
    use diesel::query_dsl::methods::FilterDsl;

    set_averages!(client, points, charts, charts_hourly, HOUR);
    set_averages!(client, points, charts_hourly, charts_daily, DAY);
    Ok(())
}

pub trait ChartsRepository {
    fn add_charts(&mut self, timeframe: ChartTimeframe, values: Vec<ChartPoint>) -> Result<usize, DatabaseError>;
    fn get_charts(&mut self, price_id: &str, period: &ChartPeriod) -> Result<Vec<ChartResult>, DatabaseError>;
    fn delete_charts(&mut self, timeframe: ChartTimeframe, before: DateTime) -> Result<usize, DatabaseError>;
    fn get_charts_by_filter(&mut self, filters: Vec<ChartFilter>) -> Result<Vec<(String, f64)>, DatabaseError>;
}

impl ChartsRepository for DatabaseClient {
    fn add_charts(&mut self, timeframe: ChartTimeframe, values: Vec<ChartPoint>) -> Result<usize, DatabaseError> {
        let rows = values.into_iter().map(|point| ChartRow::new(point.price_id, point.price, point.created_at)).collect();
        Ok(insert_chart_rows(self, timeframe, rows)?)
    }

    fn get_charts(&mut self, price_id: &str, period: &ChartPeriod) -> Result<Vec<ChartResult>, DatabaseError> {
        let since = DateTime::now() - Duration::from_mins(period.minutes());
        let bucket = sql::<Timestamp>(&format!("date_bin('{}', created_at, timestamp '2000-01-01')", period_sql(*period)));
        let points = in_chart_table!(chart_timeframe(*period), chart => QueryDsl::filter(chart::table, chart::price_id.eq(price_id))
            .filter(chart::created_at.ge(DateTimeRow::from(since)))
            .group_by(bucket.clone())
            .order(bucket.clone())
            .select((bucket, avg(chart::price).assume_not_null()))
            .load::<(DateTimeRow, f64)>(&mut self.connection)?);
        Ok(points.into_iter().map(chart_result).collect())
    }

    fn delete_charts(&mut self, timeframe: ChartTimeframe, before: DateTime) -> Result<usize, DatabaseError> {
        Ok(in_chart_table!(timeframe, chart => diesel::delete(chart::table.filter(chart::created_at.lt(DateTimeRow::from(before)))).execute(&mut self.connection)?))
    }

    fn get_charts_by_filter(&mut self, filters: Vec<ChartFilter>) -> Result<Vec<(String, f64)>, DatabaseError> {
        use crate::schema::charts::dsl::*;
        let query = filters.into_iter().fold(charts.distinct_on(price_id).order_by((price_id, created_at.desc())).into_boxed(), |q, filter| match filter {
            ChartFilter::CreatedBefore(at) => q.filter(created_at.le(DateTimeRow::from(at))),
            ChartFilter::CreatedAfter(at) => q.filter(created_at.ge(DateTimeRow::from(at))),
            ChartFilter::PriceIds(ids) => q.filter(price_id.eq_any(ids)),
        });
        Ok(query.select((price_id, price)).load(&mut self.connection)?)
    }
}

pub(crate) fn chart_price_at(client: &mut DatabaseClient, price_id: &str, at: DateTime) -> Result<Option<ChartResult>, diesel::result::Error> {
    [ChartTimeframe::Raw, ChartTimeframe::Hourly, ChartTimeframe::Daily]
        .into_iter()
        .find_map(|timeframe| {
            in_chart_table!(timeframe, chart => chart::table
                .filter(chart::price_id.eq(price_id))
                .filter(chart::created_at.le(DateTimeRow::from(at)))
                .order(chart::created_at.desc())
                .select((chart::created_at, chart::price))
                .first::<(DateTimeRow, f64)>(&mut client.connection))
            .optional()
            .transpose()
        })
        .map(|point| point.map(chart_result))
        .transpose()
}

pub(crate) fn chart_extremes(client: &mut DatabaseClient, price_id: &str, timeframe: ChartTimeframe) -> Result<MinMax<f64>, diesel::result::Error> {
    in_chart_table!(timeframe, chart => {
        let points = chart::table.filter(chart::price_id.eq(price_id)).filter(chart::price.gt(0.0)).select((chart::price, chart::created_at));
        let max = points.order_by(chart::price.desc()).first::<(f64, DateTimeRow)>(&mut client.connection).optional()?.map(DataPoint::from);
        let min = points.order_by(chart::price.asc()).first::<(f64, DateTimeRow)>(&mut client.connection).optional()?.map(DataPoint::from);
        Ok(MinMax { max, min })
    })
}

fn chart_timeframe(period: ChartPeriod) -> ChartTimeframe {
    match period {
        ChartPeriod::Hour | ChartPeriod::Day => ChartTimeframe::Raw,
        ChartPeriod::Week | ChartPeriod::Month => ChartTimeframe::Hourly,
        ChartPeriod::Year | ChartPeriod::All => ChartTimeframe::Daily,
    }
}

fn period_sql(period: ChartPeriod) -> &'static str {
    match period {
        ChartPeriod::Hour => "1 minutes",
        ChartPeriod::Day => "15 minutes",
        ChartPeriod::Week => "1 hour",
        ChartPeriod::Month => "6 hour",
        ChartPeriod::Year | ChartPeriod::All => "3 day",
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use primitives::{ChartPeriod, ChartTimeframe, DAY, DateTime, HOUR, PriceData, PriceId, PriceProvider};

    use super::{ChartPoint, chart_extremes, chart_price_at};
    use crate::{ChartsRepository, Database, DatabaseError, PricesProvidersRepository, PricesRepository};

    #[tokio::test]
    async fn test_chart_timeframes() {
        let now = DateTime::now();
        let id = PriceId::new(PriceProvider::Coingecko, "timeframes".to_string());
        let price_id = id.to_string();
        let timeframes = [
            (ChartTimeframe::Raw, ChartPeriod::Day, now - HOUR, 1.0),
            (ChartTimeframe::Hourly, ChartPeriod::Month, now - DAY * 3, 10.0),
            (ChartTimeframe::Daily, ChartPeriod::Year, now - DAY * 90, 100.0),
        ];

        let results = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_prices_providers(vec![PriceProvider::Coingecko])?;
                client.add_prices(vec![PriceData {
                    id: id.clone(),
                    provider_price_id: id.provider_price_id,
                    ..PriceData::mock()
                }])?;
                timeframes.into_iter().try_for_each(|(timeframe, _, at, price)| {
                    let points = [(at, price), (at - DAY * 30, price * 3.0), (at - DAY * 40, 0.0)].map(|(created_at, price)| ChartPoint {
                        price_id: price_id.clone(),
                        price,
                        created_at,
                    });
                    client.add_charts(timeframe, points.to_vec()).map(|_| ())
                })?;
                timeframes
                    .into_iter()
                    .map(|(timeframe, period, at, _)| {
                        let read = client.get_charts(&price_id, &period)?.into_iter().map(|(_, price)| price).collect::<Vec<_>>();
                        let extremes = chart_extremes(client, &price_id, timeframe)?;
                        let latest = chart_price_at(client, &price_id, at)?.map(|(_, price)| price);
                        let deleted = client.delete_charts(timeframe, at)?;
                        Ok((read, extremes.min.map(|point| point.value), extremes.max.map(|point| point.value), latest, deleted))
                    })
                    .collect::<Result<Vec<_>, DatabaseError>>()
            })
            .await
            .unwrap();

        assert_eq!(
            results,
            vec![
                (vec![1.0], Some(1.0), Some(3.0), Some(1.0), 2),
                (vec![10.0], Some(10.0), Some(30.0), Some(10.0), 2),
                (vec![0.0, 300.0, 100.0], Some(100.0), Some(300.0), Some(100.0), 2),
            ],
            "each timeframe reads, ranks and deletes only its own table"
        );
    }
}
