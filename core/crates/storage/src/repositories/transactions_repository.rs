use std::collections::{HashMap, HashSet};

use diesel::dsl::{count, exists};
use diesel::pg::PgConnection;
use diesel::prelude::*;
use primitives::{AssetId, ChainAddress, DateTime, Transaction, TransactionId, TransactionState as PrimitiveTransactionState, TransactionType as PrimitiveTransactionType};

use crate::models::*;
use crate::repositories::wallets_repository::wallet_addresses;
use crate::repositories::{Condition, QueryFilter, in_key_order, matching};
use crate::schema::{transactions::dsl as transactions_dsl, transactions_addresses, wallets_addresses};
use crate::sql_types::{AssetId as AssetIdRow, ChainRow, DateTimeRow, TransactionState, TransactionType};
use crate::{DatabaseClient, DatabaseError, DieselResultExt};

diesel::define_sql_function!(fn random() -> Double);

#[derive(Debug, Clone)]
pub enum TransactionFilter {
    States(Vec<PrimitiveTransactionState>),
    Chain(String),
    Hash(String),
    Ids(Vec<TransactionId>),
    After(DateTime, TransactionId),
}

impl QueryFilter<crate::schema::transactions::table> for TransactionFilter {
    fn condition(self) -> Condition<crate::schema::transactions::table> {
        use crate::schema::transactions::dsl;
        match self {
            TransactionFilter::States(states) => Box::new(dsl::state.eq_any(transaction_states(states))),
            TransactionFilter::Chain(value) => Box::new(dsl::chain.eq(value)),
            TransactionFilter::Hash(value) => Box::new(dsl::hash.eq(value)),
            TransactionFilter::Ids(ids) => ids.into_iter().fold(Box::new(dsl::hash.eq_any(Vec::<String>::new())), |filter: Condition<crate::schema::transactions::table>, id| {
                Box::new(filter.or(dsl::chain.eq(id.chain.as_ref().to_string()).and(dsl::hash.eq(id.hash))))
            }),
            TransactionFilter::After(created_at, id) => Box::new(
                dsl::created_at.gt(DateTimeRow::from(created_at)).or(dsl::created_at
                    .eq(DateTimeRow::from(created_at))
                    .and(dsl::chain.gt(id.chain.as_ref().to_string()).or(dsl::chain.eq(id.chain.as_ref().to_string()).and(dsl::hash.gt(id.hash))))),
            ),
        }
    }
}

#[derive(Debug, Clone)]
pub enum TransactionUpdate {
    State(PrimitiveTransactionState),
    Kind(PrimitiveTransactionType),
    Metadata(serde_json::Value),
}

fn transaction_states(states: Vec<PrimitiveTransactionState>) -> Vec<TransactionState> {
    states.into_iter().map(TransactionState::from).collect()
}

fn transaction_kinds(kinds: Vec<PrimitiveTransactionType>) -> Vec<TransactionType> {
    kinds.into_iter().map(TransactionType::from).collect()
}

fn transactions_with_addresses(rows: Vec<TransactionRow>, addresses: &[String]) -> Result<Vec<Transaction>, DatabaseError> {
    Ok(rows.iter().map(|row| row.as_primitive(addresses.to_vec())).collect::<Result<Vec<_>, _>>()?)
}

pub trait TransactionsRepository {
    fn get_transaction_by_id(&mut self, id: &TransactionId, wallet_addresses: Vec<String>) -> Result<Transaction, DatabaseError>;
    fn get_transactions_by_hash(&mut self, hash: &str) -> Result<Vec<Transaction>, DatabaseError>;
    fn get_transactions_by_address(&mut self, address: &str) -> Result<Vec<Transaction>, DatabaseError>;
    fn set_transactions(&mut self, transactions: Vec<Transaction>) -> Result<HashSet<TransactionId>, DatabaseError>;
    fn get_transactions_by_device_id(
        &mut self,
        _device_id: &str,
        addresses: Vec<String>,
        chains: Vec<String>,
        asset_id: Option<AssetId>,
        from_datetime: Option<DateTime>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<Transaction>, DatabaseError>;
    fn get_transactions_count_by_addresses(&mut self, addresses: Vec<String>, chains: Vec<String>) -> Result<i64, DatabaseError>;
    fn get_transactions_addresses(&mut self, min_count: i64, limit: i64, since: DateTime) -> Result<Vec<ChainAddress>, DatabaseError>;
    fn delete_transactions_addresses(&mut self, chain_addresses: Vec<ChainAddress>) -> Result<Vec<i64>, DatabaseError>;
    fn delete_orphaned_transactions(&mut self, candidate_ids: Vec<i64>) -> Result<usize, DatabaseError>;
    fn get_asset_usage_counts(&mut self, since: DateTime) -> Result<Vec<(AssetId, i64)>, DatabaseError>;
    fn get_transactions_by_filter(&mut self, filters: Vec<TransactionFilter>, limit: i64) -> Result<Vec<Transaction>, DatabaseError>;
    fn update_transactions(&mut self, filters: Vec<TransactionFilter>, updates: Vec<TransactionUpdate>) -> Result<usize, DatabaseError>;
    fn get_addresses_by_chain_and_kind(&mut self, chain: &str, kinds: Vec<PrimitiveTransactionType>, since: DateTime, limit: i64) -> Result<Vec<String>, DatabaseError>;
}

fn upsert_transaction(connection: &mut PgConnection, transaction: &Transaction) -> Result<(TransactionRow, bool), diesel::result::Error> {
    let new_transaction = NewTransactionRow::from_primitive(transaction.clone());
    let inserted = diesel::insert_into(transactions_dsl::transactions)
        .values(&new_transaction)
        .on_conflict((transactions_dsl::chain, transactions_dsl::hash))
        .do_nothing()
        .returning(TransactionRow::as_returning())
        .get_result(connection)
        .optional()?;

    if let Some(transaction) = inserted {
        return Ok((transaction, true));
    }
    let target = transactions_dsl::transactions
        .filter(transactions_dsl::chain.eq(&new_transaction.chain))
        .filter(transactions_dsl::hash.eq(&new_transaction.hash));
    let existing = target.select(TransactionRow::as_select()).first(connection)?;
    if *existing.kind == PrimitiveTransactionType::Swap && transaction.transaction_type != PrimitiveTransactionType::Swap {
        return Ok((existing, false));
    }
    diesel::update(target)
        .set((
            transactions_dsl::asset_id.eq(&new_transaction.asset_id),
            transactions_dsl::from_address.eq(&new_transaction.from_address),
            transactions_dsl::to_address.eq(&new_transaction.to_address),
            transactions_dsl::value.eq(&new_transaction.value),
            transactions_dsl::kind.eq(&new_transaction.kind),
            transactions_dsl::state.eq(TransactionState::from(existing.state.merged_with(transaction.state))),
            transactions_dsl::fee.eq(&new_transaction.fee),
            transactions_dsl::fee_asset_id.eq(&new_transaction.fee_asset_id),
            transactions_dsl::memo.eq(&new_transaction.memo),
            new_transaction.metadata.as_ref().map(|metadata| transactions_dsl::metadata.eq(metadata)),
            transactions_dsl::utxo_inputs.eq(&new_transaction.utxo_inputs),
            transactions_dsl::utxo_outputs.eq(&new_transaction.utxo_outputs),
        ))
        .returning(TransactionRow::as_returning())
        .get_result(connection)
        .map(|transaction| (transaction, false))
}

fn get_transaction_by_id(client: &mut DatabaseClient, chain: &str, hash: &str) -> Result<TransactionRow, diesel::result::Error> {
    use crate::schema::transactions::dsl;
    dsl::transactions.filter(dsl::chain.eq(chain)).filter(dsl::hash.eq(hash)).select(TransactionRow::as_select()).first(&mut client.connection)
}

fn get_transactions_by_device_id(
    client: &mut DatabaseClient,
    _device_id: &str,
    addresses: Vec<String>,
    chains: Vec<String>,
    filter_asset_id: Option<String>,
    from_datetime: Option<DateTime>,
    limit: usize,
    offset: usize,
) -> Result<Vec<TransactionRow>, diesel::result::Error> {
    use crate::schema::transactions::dsl::*;

    let wallet_transaction_ids = transactions_addresses::table
        .inner_join(wallets_addresses::table)
        .filter(wallets_addresses::address.eq_any(addresses))
        .select(transactions_addresses::transaction_id)
        .into_boxed();
    let wallet_transaction_ids = match filter_asset_id {
        Some(filter_asset) => wallet_transaction_ids.filter(transactions_addresses::asset_id.eq(filter_asset)),
        None => wallet_transaction_ids,
    };
    let query = transactions.into_boxed().filter(id.eq_any(wallet_transaction_ids)).filter(chain.eq_any(chains)).filter(state.ne(TransactionState::InTransit));
    let query = match from_datetime {
        Some(datetime) => query.filter(created_at.gt(DateTimeRow::from(datetime)).or(updated_at.gt(DateTimeRow::from(datetime)))),
        None => query,
    };

    query
        .order((created_at.desc(), id.desc()))
        .limit(limit as i64)
        .offset(offset as i64)
        .select(TransactionRow::as_select())
        .load(&mut client.connection)
}

fn get_asset_usage_counts(client: &mut DatabaseClient, since: DateTime) -> Result<Vec<(AssetIdRow, i64)>, diesel::result::Error> {
    use crate::schema::assets_addresses::dsl::*;

    assets_addresses
        .filter(updated_at.ge(DateTimeRow::from(since)))
        .group_by(asset_id)
        .select((asset_id, count(asset_id)))
        .load::<(AssetIdRow, i64)>(&mut client.connection)
}

pub(crate) fn transactions_by_wallet_since(client: &mut DatabaseClient, wallet_id: i32, since: DateTime, filters: Vec<TransactionFilter>) -> Result<Vec<TransactionRow>, diesel::result::Error> {
    use crate::schema::transactions::dsl as tx_dsl;
    use crate::schema::transactions_addresses::dsl as addr_dsl;
    use crate::schema::wallets_subscriptions::dsl as wallet_sub_dsl;

    let wallet_transaction_ids = addr_dsl::transactions_addresses
        .inner_join(wallet_sub_dsl::wallets_subscriptions.on(addr_dsl::address_id.eq(wallet_sub_dsl::address_id)))
        .filter(wallet_sub_dsl::wallet_id.eq(wallet_id))
        .select(addr_dsl::transaction_id);

    tx_dsl::transactions
        .filter(matching(filters))
        .filter(tx_dsl::created_at.ge(DateTimeRow::from(since)))
        .filter(tx_dsl::id.eq_any(wallet_transaction_ids))
        .select(TransactionRow::as_select())
        .load(&mut client.connection)
}

impl TransactionsRepository for DatabaseClient {
    fn get_transaction_by_id(&mut self, id: &TransactionId, wallet_addresses: Vec<String>) -> Result<Transaction, DatabaseError> {
        let row = get_transaction_by_id(self, id.chain.as_ref(), &id.hash).or_not_found(id.to_string())?;
        Ok(row.as_primitive(wallet_addresses)?)
    }

    fn get_transactions_by_hash(&mut self, transaction_hash: &str) -> Result<Vec<Transaction>, DatabaseError> {
        use crate::schema::transactions::dsl;

        let rows = dsl::transactions
            .filter(dsl::hash.eq(transaction_hash))
            .order(dsl::created_at.desc())
            .select(TransactionRow::as_select())
            .load(&mut self.connection)?;
        transactions_with_addresses(rows, &[])
    }

    fn get_transactions_by_address(&mut self, address: &str) -> Result<Vec<Transaction>, DatabaseError> {
        use crate::schema::transactions::dsl;

        let address_transaction_ids = transactions_addresses::table
            .inner_join(wallets_addresses::table)
            .filter(wallets_addresses::address.eq(address))
            .select(transactions_addresses::transaction_id);
        let rows = dsl::transactions.filter(dsl::id.eq_any(address_transaction_ids)).select(TransactionRow::as_select()).load(&mut self.connection)?;
        transactions_with_addresses(rows, &[])
    }

    fn set_transactions(&mut self, transactions: Vec<Transaction>) -> Result<HashSet<TransactionId>, DatabaseError> {
        let transactions = in_key_order(transactions, |transaction| transaction.id.to_string());
        let addresses = transactions
            .iter()
            .flat_map(Transaction::assets_addresses)
            .map(|asset_address| asset_address.address)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let address_ids: HashMap<String, i32> = wallet_addresses(self, addresses)?.into_iter().map(|row| (row.address, row.id)).collect();
        Ok(self.connection.transaction::<_, diesel::result::Error, _>(|conn| {
            transactions
                .into_iter()
                .map(|transaction| {
                    let (stored, is_inserted) = upsert_transaction(conn, &transaction)?;

                    let wallet_address_rows = NewTransactionAddressesRow::from_transaction(stored.id, &transaction, &address_ids);
                    if !wallet_address_rows.is_empty() {
                        use crate::schema::transactions_addresses::dsl as addr_dsl;
                        diesel::insert_into(addr_dsl::transactions_addresses)
                            .values(&wallet_address_rows)
                            .on_conflict((addr_dsl::address_id, addr_dsl::transaction_id, addr_dsl::asset_id))
                            .do_nothing()
                            .execute(conn)?;
                    }

                    Ok(is_inserted.then_some(transaction.id))
                })
                .collect::<Result<Vec<_>, diesel::result::Error>>()
                .map(|transaction_ids| transaction_ids.into_iter().flatten().collect())
        })?)
    }

    fn get_transactions_by_device_id(
        &mut self,
        _device_id: &str,
        addresses: Vec<String>,
        chains: Vec<String>,
        asset_id: Option<AssetId>,
        from_datetime: Option<DateTime>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<Transaction>, DatabaseError> {
        let rows = get_transactions_by_device_id(self, _device_id, addresses.clone(), chains, asset_id.map(|id| id.to_string()), from_datetime, limit, offset)?;
        transactions_with_addresses(rows, &addresses)
    }

    fn get_transactions_count_by_addresses(&mut self, addresses: Vec<String>, chains: Vec<String>) -> Result<i64, DatabaseError> {
        use crate::schema::transactions::dsl::*;

        if addresses.is_empty() || chains.is_empty() {
            return Ok(0);
        }

        let wallet_transaction_ids = transactions_addresses::table
            .inner_join(wallets_addresses::table)
            .filter(wallets_addresses::address.eq_any(addresses))
            .select(transactions_addresses::transaction_id);
        Ok(transactions
            .filter(id.eq_any(wallet_transaction_ids))
            .filter(chain.eq_any(chains))
            .filter(state.ne(TransactionState::InTransit))
            .select(count(id))
            .first(&mut self.connection)?)
    }

    fn get_transactions_addresses(&mut self, min_count: i64, limit: i64, since: DateTime) -> Result<Vec<ChainAddress>, DatabaseError> {
        use crate::schema::transactions::dsl as tx_dsl;

        Ok(transactions_addresses::table
            .inner_join(tx_dsl::transactions)
            .inner_join(wallets_addresses::table)
            .filter(tx_dsl::created_at.ge(DateTimeRow::from(since)))
            .select((wallets_addresses::address, tx_dsl::chain))
            .group_by((wallets_addresses::address, tx_dsl::chain))
            .having(count(wallets_addresses::address).gt(min_count))
            .order_by(count(wallets_addresses::address).desc())
            .limit(limit)
            .load::<AddressChainIdResultRow>(&mut self.connection)?
            .into_iter()
            .map(|row| ChainAddress::new(row.chain_id.0, row.address))
            .collect())
    }

    fn delete_transactions_addresses(&mut self, chain_addresses: Vec<ChainAddress>) -> Result<Vec<i64>, DatabaseError> {
        use crate::schema::transactions::dsl as tx_dsl;
        use crate::schema::transactions_addresses::dsl as addr_dsl;

        if chain_addresses.is_empty() {
            return Ok(vec![]);
        }

        Ok(self.connection.transaction::<_, diesel::result::Error, _>(|connection| {
            chain_addresses
                .into_iter()
                .map(|chain_address| {
                    diesel::delete(
                        addr_dsl::transactions_addresses
                            .filter(addr_dsl::address_id.eq_any(wallets_addresses::table.filter(wallets_addresses::address.eq(chain_address.address)).select(wallets_addresses::id)))
                            .filter(exists(tx_dsl::transactions.filter(tx_dsl::id.eq(addr_dsl::transaction_id)).filter(tx_dsl::chain.eq(ChainRow::from(chain_address.chain))))),
                    )
                    .returning(addr_dsl::transaction_id)
                    .load::<i64>(connection)
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|deleted_ids| deleted_ids.into_iter().flatten().collect())
        })?)
    }

    fn delete_orphaned_transactions(&mut self, candidate_ids: Vec<i64>) -> Result<usize, DatabaseError> {
        use crate::schema::transactions::dsl::*;
        use crate::schema::transactions_addresses::dsl as addr;
        use crate::schema::transactions_perpetuals::dsl as perpetuals;
        use crate::schema::transactions_swaps::dsl as swaps;

        if candidate_ids.is_empty() {
            return Ok(0);
        }

        let ids: Vec<i64> = transactions
            .filter(id.eq_any(&candidate_ids))
            .left_outer_join(addr::transactions_addresses.on(id.eq(addr::transaction_id)))
            .filter(addr::transaction_id.is_null())
            .left_outer_join(swaps::transactions_swaps.on(id.eq(swaps::transaction_id)))
            .filter(swaps::transaction_id.is_null())
            .left_outer_join(perpetuals::transactions_perpetuals.on(id.eq(perpetuals::transaction_id)))
            .filter(perpetuals::transaction_id.is_null())
            .select(id)
            .load(&mut self.connection)?;

        if ids.is_empty() {
            return Ok(0);
        }

        Ok(diesel::delete(transactions.filter(id.eq_any(ids))).execute(&mut self.connection)?)
    }

    fn get_asset_usage_counts(&mut self, since: DateTime) -> Result<Vec<(AssetId, i64)>, DatabaseError> {
        Ok(get_asset_usage_counts(self, since)?.into_iter().map(|(asset_id, count)| (asset_id.into(), count)).collect())
    }

    fn get_transactions_by_filter(&mut self, filters: Vec<TransactionFilter>, limit: i64) -> Result<Vec<Transaction>, DatabaseError> {
        use crate::schema::transactions::dsl;
        let query = dsl::transactions.filter(matching(filters)).into_boxed();

        let rows: Vec<TransactionRow> = query
            .order((dsl::created_at.asc(), dsl::chain.asc(), dsl::hash.asc()))
            .limit(limit)
            .select(TransactionRow::as_select())
            .load(&mut self.connection)?;
        Ok(rows.iter().map(|row| row.as_primitive(row.get_addresses())).collect::<Result<Vec<_>, _>>()?)
    }

    fn update_transactions(&mut self, filters: Vec<TransactionFilter>, updates: Vec<TransactionUpdate>) -> Result<usize, DatabaseError> {
        use crate::schema::transactions::dsl;
        Ok(updates.into_iter().try_fold(0, |total, update| {
            let target = dsl::transactions.filter(matching(filters.clone()));
            let updated = match update {
                TransactionUpdate::State(state) => diesel::update(target).set(dsl::state.eq(TransactionState::from(state))).execute(&mut self.connection)?,
                TransactionUpdate::Kind(kind) => diesel::update(target).set(dsl::kind.eq(TransactionType::from(kind))).execute(&mut self.connection)?,
                TransactionUpdate::Metadata(metadata) => diesel::update(target).set(dsl::metadata.eq(metadata)).execute(&mut self.connection)?,
            };
            Ok::<_, diesel::result::Error>(total + updated)
        })?)
    }

    fn get_addresses_by_chain_and_kind(&mut self, chain: &str, kinds: Vec<PrimitiveTransactionType>, since: DateTime, limit: i64) -> Result<Vec<String>, DatabaseError> {
        use crate::schema::transactions::dsl as tx_dsl;

        Ok(transactions_addresses::table
            .inner_join(tx_dsl::transactions)
            .inner_join(wallets_addresses::table)
            .filter(tx_dsl::chain.eq(chain))
            .filter(tx_dsl::kind.eq_any(transaction_kinds(kinds)))
            .filter(tx_dsl::state.eq(TransactionState::Confirmed))
            .filter(tx_dsl::created_at.ge(DateTimeRow::from(since)))
            .group_by(wallets_addresses::address)
            .select(wallets_addresses::address)
            .order(random())
            .limit(limit)
            .load::<String>(&mut self.connection)?)
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use std::collections::HashSet;

    use num_bigint::BigUint;
    use primitives::{Asset, Chain, DateTime, Transaction, TransactionDirection, TransactionId, TransactionState, TransactionType};
    use std::time::Duration;

    use super::TransactionFilter;
    use crate::{AssetsRepository, ChainsRepository, Database, DatabaseError, TransactionsRepository, WalletsRepository};

    #[tokio::test]
    async fn test_transaction_pagination_keeps_timestamp_and_hash_ties() {
        let database = Database::mock();
        let created_at = DateTime::UNIX_EPOCH;
        let hash = "0xintransitpagination";
        let transactions = [
            (Chain::Solana, hash, created_at),
            (Chain::Ethereum, hash, created_at),
            (Chain::Arbitrum, hash, created_at),
            (Chain::Ethereum, "0xintransitpaginationnew", created_at + Duration::from_secs(1)),
        ]
        .into_iter()
        .map(|(chain, hash, created_at)| Transaction {
            id: TransactionId::new(chain, hash.to_string()),
            asset_id: chain.as_asset_id(),
            fee_asset_id: chain.as_asset_id(),
            created_at,
            ..Transaction::mock()
        })
        .collect::<Vec<_>>();
        let (first, second, third, newer) = database
            .run(move |client| -> Result<_, DatabaseError> {
                let chains = vec![Chain::Arbitrum, Chain::Ethereum, Chain::Solana];
                client.add_chains(chains.clone())?;
                client.add_assets(chains.into_iter().map(|chain| Asset::from_chain(chain).as_basic_primitive()).collect())?;
                client.set_transactions(transactions)?;
                let first = client.get_transactions_by_filter(vec![TransactionFilter::Hash(hash.to_string())], 2)?;
                let last = first.last().unwrap();
                let second = client.get_transactions_by_filter(vec![TransactionFilter::Hash(hash.to_string()), TransactionFilter::After(last.created_at, last.id.clone())], 2)?;
                let last = second.last().unwrap();
                let third = client.get_transactions_by_filter(vec![TransactionFilter::Hash(hash.to_string()), TransactionFilter::After(last.created_at, last.id.clone())], 2)?;
                let newer = client.get_transactions_by_filter(vec![TransactionFilter::Hash("0xintransitpaginationnew".to_string()), TransactionFilter::After(last.created_at, last.id.clone())], 2)?;
                Ok((first, second, third, newer))
            })
            .await
            .unwrap();

        assert_eq!(first.iter().map(|transaction| transaction.id.chain).collect::<Vec<_>>(), vec![Chain::Arbitrum, Chain::Ethereum]);
        assert_eq!(second.iter().map(|transaction| transaction.id.chain).collect::<Vec<_>>(), vec![Chain::Solana]);
        assert!(third.is_empty());
        assert_eq!(newer.len(), 1);
        assert_eq!(newer[0].id.chain, Chain::Ethereum);
    }

    #[tokio::test]
    async fn test_ids_filter_matches_the_hash_on_its_own_chain() {
        let database = Database::mock();
        let transactions = [(Chain::Ethereum, "0xidsfilterone"), (Chain::Arbitrum, "0xidsfilterone"), (Chain::Arbitrum, "0xidsfiltertwo")].map(|(chain, hash)| Transaction {
            id: TransactionId::new(chain, hash.to_string()),
            asset_id: chain.as_asset_id(),
            fee_asset_id: chain.as_asset_id(),
            ..Transaction::mock()
        });
        let ids = HashSet::from([transactions[0].id.clone(), transactions[2].id.clone()]);
        let requested = ids.iter().cloned().collect();
        let (found, none) = database
            .run(move |client| -> Result<_, DatabaseError> {
                let chains = vec![Chain::Arbitrum, Chain::Ethereum];
                client.add_chains(chains.clone())?;
                client.add_assets(chains.into_iter().map(|chain| Asset::from_chain(chain).as_basic_primitive()).collect())?;
                client.set_transactions(transactions.to_vec())?;
                Ok((
                    client.get_transactions_by_filter(vec![TransactionFilter::Ids(requested)], 10)?,
                    client.get_transactions_by_filter(vec![TransactionFilter::Ids(vec![])], 10)?,
                ))
            })
            .await
            .unwrap();

        assert_eq!(found.into_iter().map(|transaction| transaction.id).collect::<HashSet<_>>(), ids);
        assert!(none.is_empty());
    }

    #[tokio::test]
    async fn test_get_transaction_by_id_direction_from_wallet_addresses() {
        let database = Database::mock();
        let transaction = Transaction {
            id: TransactionId::new(Chain::Ethereum, "0xdirectiontest".to_string()),
            ..Transaction::mock()
        };
        let id = transaction.id.clone();
        let (incoming, outgoing, by_hash) = database
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                client.set_transactions(vec![transaction])?;
                Ok((
                    client.get_transaction_by_id(&id, vec!["0xto".to_string()])?,
                    client.get_transaction_by_id(&id, vec!["0xfrom".to_string()])?,
                    client.get_transactions_by_hash("0xdirectiontest")?,
                ))
            })
            .await
            .unwrap();

        assert_eq!(incoming.direction, TransactionDirection::Incoming);
        assert_eq!(outgoing.direction, TransactionDirection::Outgoing);
        assert_eq!(by_hash.len(), 1);
        assert_eq!(by_hash[0].from, "0xfrom");
        assert_eq!(by_hash[0].to, "0xto");
    }

    #[tokio::test]
    async fn test_get_transactions_by_device_id_returns_transaction_once_for_multiple_wallet_addresses() {
        let database = Database::mock();
        let transaction = Transaction {
            id: TransactionId::new(Chain::Ethereum, "0xdevicehistorytest".to_string()),
            ..Transaction::mock()
        };
        let transactions = database
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                client.add_wallet_addresses(vec!["0xfrom".to_string(), "0xto".to_string()])?;
                client.set_transactions(vec![transaction])?;
                client.get_transactions_by_device_id("", vec!["0xfrom".to_string(), "0xto".to_string()], vec![Chain::Ethereum.to_string()], None, None, 10, 0)
            })
            .await
            .unwrap();

        assert_eq!(transactions.len(), 1);
        assert_eq!(transactions[0].id.hash, "0xdevicehistorytest");
    }

    #[tokio::test]
    async fn test_get_addresses_by_chain_and_kind_takes_at_most_limit() {
        let database = Database::mock();
        let transaction = Transaction {
            id: TransactionId::new(Chain::Cosmos, "stakelimittest".to_string()),
            asset_id: Chain::Cosmos.as_asset_id(),
            fee_asset_id: Chain::Cosmos.as_asset_id(),
            from: "stakelimitfrom".to_string(),
            to: "stakelimitto".to_string(),
            transaction_type: TransactionType::StakeDelegate,
            ..Transaction::mock()
        };
        let (all, limited) = database
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Cosmos])?;
                client.add_assets(vec![Asset::from_chain(Chain::Cosmos).as_basic_primitive()])?;
                client.add_wallet_addresses(vec!["stakelimitfrom".to_string(), "stakelimitto".to_string()])?;
                client.set_transactions(vec![transaction])?;
                Ok((
                    client.get_addresses_by_chain_and_kind(Chain::Cosmos.as_ref(), vec![TransactionType::StakeDelegate], DateTime::UNIX_EPOCH, i64::MAX)?,
                    client.get_addresses_by_chain_and_kind(Chain::Cosmos.as_ref(), vec![TransactionType::StakeDelegate], DateTime::UNIX_EPOCH, 1)?,
                ))
            })
            .await
            .unwrap();

        assert!(all.contains(&"stakelimitfrom".to_string()) && all.contains(&"stakelimitto".to_string()));
        assert_eq!(all.len(), all.iter().collect::<HashSet<_>>().len());
        assert_eq!(limited.len(), 1);
    }

    #[tokio::test]
    async fn test_upsert_transactions_links_only_wallet_addresses() {
        let database = Database::mock();
        let transaction = Transaction {
            id: TransactionId::new(Chain::Ethereum, "0xwalletlinktest".to_string()),
            from: "0xlinkfrom".to_string(),
            to: "0xlinkto".to_string(),
            ..Transaction::mock()
        };
        let chains = vec![Chain::Ethereum.to_string()];
        let (from_before, to_before, from_after) = database
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                client.add_wallet_addresses(vec!["0xlinkto".to_string()])?;
                client.set_transactions(vec![transaction.clone()])?;
                let from_before = client.get_transactions_count_by_addresses(vec!["0xlinkfrom".to_string()], chains.clone())?;
                let to_before = client.get_transactions_count_by_addresses(vec!["0xlinkto".to_string()], chains.clone())?;
                client.add_wallet_addresses(vec!["0xlinkfrom".to_string()])?;
                client.set_transactions(vec![transaction])?;
                let from_after = client.get_transactions_count_by_addresses(vec!["0xlinkfrom".to_string()], chains)?;
                Ok((from_before, to_before, from_after))
            })
            .await
            .unwrap();

        assert_eq!(from_before, 0);
        assert_eq!(to_before, 1);
        assert_eq!(from_after, 1);
    }

    #[tokio::test]
    async fn test_upsert_transaction_replaces_asset_with_value() {
        let database = Database::mock();
        let token = Asset::mock_spl_token();
        let call = Transaction {
            id: TransactionId::new(Chain::Solana, "upsertassettest".to_string()),
            asset_id: Chain::Solana.as_asset_id(),
            fee_asset_id: Chain::Solana.as_asset_id(),
            transaction_type: TransactionType::SmartContractCall,
            value: BigUint::from(2_993_832u64),
            ..Transaction::mock()
        };
        let swap = Transaction {
            asset_id: token.id.clone(),
            transaction_type: TransactionType::Swap,
            value: BigUint::from(13_002_173_634u64),
            ..call.clone()
        };
        let stored = database
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Solana])?;
                client.add_assets(vec![Asset::from_chain(Chain::Solana).as_basic_primitive(), token.as_basic_primitive()])?;
                client.set_transactions(vec![call])?;
                client.set_transactions(vec![swap])?;
                client.get_transactions_by_hash("upsertassettest")
            })
            .await
            .unwrap();

        assert_eq!(stored[0].asset_id, Asset::mock_spl_token().id);
        assert_eq!(stored[0].value, BigUint::from(13_002_173_634u64));
    }

    #[tokio::test]
    async fn test_upsert_transaction_keeps_a_completed_swap() {
        let database = Database::mock();
        let in_transit = Transaction {
            id: TransactionId::new(Chain::Ethereum, "0xcompletedswaptest".to_string()),
            transaction_type: TransactionType::Swap,
            state: TransactionState::InTransit,
            ..Transaction::mock()
        };
        let completed = Transaction {
            state: TransactionState::Confirmed,
            ..in_transit.clone()
        };
        let stored = database
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                client.set_transactions(vec![in_transit.clone()])?;
                client.set_transactions(vec![completed])?;
                client.set_transactions(vec![in_transit])?;
                client.get_transactions_by_hash("0xcompletedswaptest")
            })
            .await
            .unwrap();

        assert_eq!(stored[0].state, TransactionState::Confirmed);
    }

    #[tokio::test]
    async fn test_a_refunded_swap_is_listed_under_the_returned_asset() {
        let usdc = Asset::mock_ethereum_usdc();
        let swap = Transaction::mock_refunded_swap(usdc.id.clone());
        let listed = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Bitcoin, Chain::Ethereum])?;
                client.add_assets([Asset::mock_btc(), Asset::mock_eth(), usdc.clone()].map(|asset| asset.as_basic_primitive()).to_vec())?;
                client.add_wallet_addresses(vec![swap.from.clone()])?;
                client.set_transactions(vec![swap.clone()])?;
                client.get_transactions_by_device_id("", vec![swap.from], vec![Chain::Ethereum.to_string()], Some(usdc.id), None, 10, 0)
            })
            .await
            .unwrap();

        assert_eq!(listed.len(), 1);
    }
}

pub(crate) fn transaction_row_id(client: &mut DatabaseClient, transaction_id: &TransactionId) -> Result<i64, DatabaseError> {
    use crate::schema::transactions::dsl::*;
    Ok(transactions.filter(chain.eq(transaction_id.chain.as_ref())).filter(hash.eq(&transaction_id.hash)).select(id).first(&mut client.connection)?)
}
