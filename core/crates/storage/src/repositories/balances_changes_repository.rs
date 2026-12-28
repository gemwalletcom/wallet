use diesel::dsl::{exists, not};
use diesel::prelude::*;
use primitives::{AssetBalanceChange, Chain, ChainAddress, TransactionState as PrimitiveTransactionState};

use super::wallets_repository::wallet_addresses;
use crate::diff;
use crate::models::BalanceChangeRow;
use crate::schema::{assets, balances_changes, transactions, transactions_addresses, wallets_addresses, wallets_subscriptions};
use crate::sql_types::{AssetId, ChainRow, DateTimeRow, TransactionState};
use crate::{DatabaseClient, DatabaseError};

pub trait BalancesChangesRepository {
    fn get_balance_changes(&mut self, addresses: Vec<String>) -> Result<Vec<AssetBalanceChange>, DatabaseError>;
    fn set_balance_changes(&mut self, address: &str, changes: Vec<AssetBalanceChange>, batch_size: usize) -> Result<usize, DatabaseError>;
    fn get_outdated_balance_changes_addresses(&mut self, limit: usize) -> Result<Vec<ChainAddress>, DatabaseError>;
}

impl BalancesChangesRepository for DatabaseClient {
    fn get_balance_changes(&mut self, addresses: Vec<String>) -> Result<Vec<AssetBalanceChange>, DatabaseError> {
        balances_changes::table
            .inner_join(wallets_addresses::table)
            .filter(wallets_addresses::address.eq_any(addresses))
            .order(balances_changes::created_at.asc())
            .select(BalanceChangeRow::as_select())
            .load(&mut self.connection)?
            .iter()
            .map(BalanceChangeRow::as_primitive)
            .collect()
    }

    fn set_balance_changes(&mut self, address: &str, changes: Vec<AssetBalanceChange>, batch_size: usize) -> Result<usize, DatabaseError> {
        let Some(wallet_address) = wallet_addresses(self, vec![address.to_string()])?.into_iter().next() else {
            return Ok(0);
        };
        let changes = diff::compare(changes, self.get_balance_changes(vec![address.to_string()])?);
        let deleted = changes.missing.into_iter().try_fold(0, |deleted, change| {
            let key = (wallet_address.id, AssetId::from(change.asset_id), DateTimeRow::from(change.created_at));
            Ok::<_, DatabaseError>(deleted + diesel::delete(balances_changes::table.find(key)).execute(&mut self.connection)?)
        })?;
        let rows = changes.different.into_iter().map(|change| BalanceChangeRow::from_primitive(wallet_address.id, change)).collect::<Vec<_>>();
        rows.chunks(batch_size)
            .try_fold(deleted, |changed, rows| Ok(changed + diesel::insert_into(balances_changes::table).values(rows).execute(&mut self.connection)?))
    }

    fn get_outdated_balance_changes_addresses(&mut self, limit: usize) -> Result<Vec<ChainAddress>, DatabaseError> {
        let pending = PrimitiveTransactionState::pending().into_iter().map(TransactionState::from).collect::<Vec<_>>();
        let deprecated = Chain::deprecated().into_iter().map(ChainRow::from).collect::<Vec<_>>();
        let addresses = transactions_addresses::table
            .inner_join(transactions::table)
            .inner_join(wallets_addresses::table)
            .inner_join(assets::table)
            .filter(transactions::state.ne_all(pending))
            .filter(transactions::chain.ne_all(deprecated))
            .filter(assets::chain.eq(transactions::chain))
            .filter(exists(
                wallets_subscriptions::table
                    .filter(wallets_subscriptions::chain.eq(transactions::chain))
                    .filter(wallets_subscriptions::address_id.eq(transactions_addresses::address_id)),
            ))
            .filter(not(exists(
                balances_changes::table
                    .filter(balances_changes::address_id.eq(transactions_addresses::address_id))
                    .filter(balances_changes::asset_id.eq(transactions_addresses::asset_id))
                    .filter(balances_changes::created_at.ge(transactions::created_at)),
            )))
            .select((transactions::chain, wallets_addresses::address))
            .distinct()
            .limit(limit as i64)
            .load::<(ChainRow, String)>(&mut self.connection)?;
        Ok(addresses.into_iter().map(|(chain, address)| ChainAddress::new(chain.0, address)).collect())
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use primitives::{Asset, AssetBalanceChange, Chain, ChainAddress, Currency, DateTime, Device, FiatRate, FiatRateProvider, Transaction, TransactionType};

    use crate::{AssetsRepository, BalancesChangesRepository, ChainsRepository, Database, DatabaseError, DevicesRepository, FiatRepository, NewWallet, TransactionsRepository, WalletsRepository};

    #[tokio::test]
    async fn test_set_balance_changes() {
        let asset = Asset::mock_btc();
        let address = "bc1qbalancechanges".to_string();
        let received = AssetBalanceChange::mock(asset.id.clone(), 100, 1_700_000_000);
        let sent = AssetBalanceChange::mock(asset.id.clone(), -60, 1_700_086_400);
        let corrected = AssetBalanceChange::mock(asset.id.clone(), -70, 1_700_086_400);
        let updates = vec![vec![received.clone(), sent], vec![received.clone(), corrected.clone()], vec![received.clone(), corrected.clone()], vec![corrected.clone()]];

        let (unknown, writes, stored) = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Bitcoin])?;
                client.set_assets(vec![asset])?;
                let unknown = client.set_balance_changes(&address, vec![received], 1)?;
                client.add_wallet_addresses(vec![address.clone()])?;
                let writes = updates.into_iter().map(|changes| client.set_balance_changes(&address, changes, 1)).collect::<Result<Vec<_>, _>>()?;
                Ok((unknown, writes, client.get_balance_changes(vec![address])?))
            })
            .await
            .unwrap();

        assert_eq!(unknown, 0);
        assert_eq!(writes, vec![2, 2, 0, 1], "only what changed is written");
        assert_eq!(stored, vec![corrected]);
    }

    #[tokio::test]
    async fn test_get_outdated_balance_changes_addresses() {
        let asset = Asset::mock_btc();
        let address = "bc1qbalancechanges".to_string();
        let deprecated_asset = Asset::from_chain(Chain::Abstract);
        let transaction = |asset: &Asset| Transaction {
            to: address.clone(),
            created_at: DateTime::from_timestamp(1_700_086_400),
            ..Transaction::mock_with_params(asset.id.clone(), TransactionType::Transfer, 100u64.into())
        };
        let transactions = vec![transaction(&asset), transaction(&deprecated_asset)];
        let updates = vec![vec![], vec![AssetBalanceChange::mock(asset.id.clone(), 100, 1_700_000_000)], vec![AssetBalanceChange::mock(asset.id.clone(), 0, 1_700_086_400)]];
        let expected = vec![ChainAddress::new(Chain::Bitcoin, address.clone())];

        let addresses = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                client.set_fiat_rates(FiatRateProvider::Coingecko, vec![FiatRate { symbol: Currency::USD, rate: 1.0 }])?;
                client.add_chains(vec![Chain::Bitcoin, Chain::Abstract])?;
                client.set_assets(vec![asset, deprecated_asset])?;
                client.add_device(Device::mock())?;
                let device = client.get_device_record(&Device::mock().id)?;
                let wallet = client.get_or_create_wallet(NewWallet::mock("balance-changes"))?;
                client.add_subscriptions(device.id, vec![(wallet.id, Chain::Bitcoin, address.clone()), (wallet.id, Chain::Abstract, address.clone())])?;
                client.set_transactions(transactions)?;
                updates
                    .into_iter()
                    .map(|changes| {
                        client.set_balance_changes(&address, changes, 1)?;
                        client.get_outdated_balance_changes_addresses(10)
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .await
            .unwrap();

        assert_eq!(addresses, vec![expected.clone(), expected, vec![]], "an address is outdated until its changes cover its last transaction");
    }
}
