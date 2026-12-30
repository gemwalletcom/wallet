pub mod api_clients_repository;
pub mod assets_addresses_repository;
pub mod assets_links_repository;
pub mod assets_repository;
pub mod assets_usage_ranks_repository;
pub mod balances_changes_repository;
pub mod chains_repository;
pub mod charts_repository;
pub mod config_repository;
pub mod devices_repository;
pub mod features_repository;
pub mod fee_estimates_repository;
pub mod fiat_repository;
pub mod migrations_repository;
pub mod nft_repository;
pub mod notifications_repository;
pub mod parser_state_repository;
pub mod perpetuals_addresses_repository;
pub mod perpetuals_repository;
pub mod price_alerts_repository;
pub mod prices_providers_repository;
pub mod prices_repository;
pub mod releases_repository;
pub mod rewards_redemptions_repository;
pub mod rewards_repository;
pub mod risk_signals_repository;
pub mod scan_addresses_repository;
pub mod scan_detections_repository;
pub mod scan_websites_repository;
pub mod support_sessions_repository;
pub mod tag_repository;
pub mod transactions_perpetuals_repository;
pub mod transactions_repository;
pub mod transactions_swaps_repository;
pub mod wallets_repository;

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

use diesel::dsl::sql;
use diesel::pg::Pg;
use diesel::sql_types::Bool;
use diesel::{BoolExpressionMethods, BoxableExpression, QueryResult};

const ROWS_PER_INSERT: usize = 1_000;

pub(crate) fn in_key_order<T, K: Ord>(values: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
    values.into_iter().enumerate().map(|(index, value)| ((key(&value), index), value)).collect::<BTreeMap<_, _>>().into_values().collect()
}

pub(crate) fn insert_in_batches<T>(rows: &[T], insert: impl FnMut(&[T]) -> QueryResult<usize>) -> QueryResult<usize> {
    rows.chunks(ROWS_PER_INSERT).map(insert).sum()
}

pub(crate) fn grouped<K: Eq + Hash, V>(values: impl IntoIterator<Item = (K, V)>) -> HashMap<K, Vec<V>> {
    values.into_iter().fold(HashMap::new(), |mut groups, (key, value)| {
        groups.entry(key).or_default().push(value);
        groups
    })
}

pub(crate) type Condition<T> = Box<dyn BoxableExpression<T, Pg, SqlType = Bool>>;

pub(crate) trait QueryFilter<T> {
    fn condition(self) -> Condition<T>;
}

pub(crate) fn matching<T: 'static, F: QueryFilter<T>>(filters: Vec<F>) -> Condition<T> {
    filters.into_iter().map(QueryFilter::condition).fold(Box::new(sql::<Bool>("TRUE")), |all, condition| Box::new(all.and(condition)))
}

#[cfg(test)]
mod tests {
    use diesel::result::Error;

    use super::*;

    #[test]
    fn test_insert_in_batches() {
        assert_eq!(insert_in_batches(&[0; 2_500], |rows| Ok(rows.len())), Ok(2_500));
        assert_eq!(insert_in_batches(&[0; 2_500], |rows| if rows.len() > ROWS_PER_INSERT { Err(Error::NotFound) } else { Ok(1) }), Ok(3));
        assert_eq!(insert_in_batches(&[0; 0], |_| Err(Error::NotFound)), Ok(0));
        assert_eq!(insert_in_batches(&[0; 1], |_| Err(Error::NotFound)), Err(Error::NotFound));
    }
}
