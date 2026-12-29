use std::collections::HashSet;

use diesel::prelude::*;
use primitives::AssetBalanceChange;

use super::assets_repository::asset_rows;
use super::wallets_repository::wallet_addresses;
use crate::diff;
use crate::models::BalanceChangeRow;
use crate::schema::{balances_changes, wallets_addresses};
use crate::sql_types::{AssetId, DateTimeRow};
use crate::{DatabaseClient, DatabaseError};

pub trait BalancesChangesRepository {
    fn get_balance_changes(&mut self, addresses: Vec<String>) -> Result<Vec<AssetBalanceChange>, DatabaseError>;
    fn set_balance_changes(&mut self, address: &str, changes: Vec<AssetBalanceChange>, batch_size: usize) -> Result<usize, DatabaseError>;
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
        let asset_ids = changes.iter().map(|change| change.asset_id.to_string()).collect::<HashSet<_>>();
        let assets = asset_rows(self, asset_ids.into_iter().collect())?.into_iter().map(|asset| asset.id).collect::<HashSet<_>>();
        let is_listed = |change: &AssetBalanceChange| assets.contains(&change.asset_id.to_string());
        let stored = self.get_balance_changes(vec![address.to_string()])?;
        let changes = diff::compare(changes.into_iter().filter(is_listed).collect(), stored.into_iter().filter(is_listed).collect());
        let deleted = changes.missing.into_iter().try_fold(0, |deleted, change| {
            let key = (wallet_address.id, AssetId::from(change.asset_id), DateTimeRow::from(change.created_at));
            Ok::<_, DatabaseError>(deleted + diesel::delete(balances_changes::table.find(key)).execute(&mut self.connection)?)
        })?;
        let rows = changes.different.into_iter().map(|change| BalanceChangeRow::from_primitive(wallet_address.id, change)).collect::<Vec<_>>();
        rows.chunks(batch_size)
            .try_fold(deleted, |changed, rows| Ok(changed + diesel::insert_into(balances_changes::table).values(rows).execute(&mut self.connection)?))
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use primitives::{Asset, AssetBalanceChange, AssetId, Chain};

    use crate::{AssetsRepository, BalancesChangesRepository, ChainsRepository, Database, DatabaseError, WalletsRepository};

    #[tokio::test]
    async fn test_set_balance_changes() {
        let asset = Asset::mock_btc();
        let address = "bc1qbalancechanges".to_string();
        let received = AssetBalanceChange::mock(asset.id.clone(), 100, 1_700_000_000);
        let sent = AssetBalanceChange::mock(asset.id.clone(), -60, 1_700_086_400);
        let corrected = AssetBalanceChange::mock(asset.id.clone(), -70, 1_700_086_400);
        let unknown_asset = AssetBalanceChange::mock(AssetId::from_token(Chain::Bitcoin, "unknown"), 100, 1_700_000_000);
        let updates = vec![
            vec![received.clone(), unknown_asset, sent],
            vec![received.clone(), corrected.clone()],
            vec![received.clone(), corrected.clone()],
            vec![corrected.clone()],
            vec![],
        ];

        let (unknown_address, writes, stored) = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Bitcoin])?;
                client.set_assets(vec![asset])?;
                let unknown_address = client.set_balance_changes(&address, vec![received], 1)?;
                client.add_wallet_addresses(vec![address.clone()])?;
                let writes = updates.into_iter().map(|changes| client.set_balance_changes(&address, changes, 1)).collect::<Result<Vec<_>, _>>()?;
                Ok((unknown_address, writes, client.get_balance_changes(vec![address])?))
            })
            .await
            .unwrap();

        assert_eq!(unknown_address, 0);
        assert_eq!(
            writes,
            vec![2, 2, 0, 1, 0],
            "only what changed is written, an asset Gem does not list is left out, and an asset missing from the answer keeps its history"
        );
        assert_eq!(stored, vec![corrected]);
    }
}
