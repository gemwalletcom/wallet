use std::collections::{HashMap, HashSet};

use diesel::dsl::{max, min};
use diesel::prelude::*;
use primitives::{Chain, ChainAddress, DateTime, Device, DeviceSubscription, WalletId, WalletSource, WalletType};

use crate::models::{DeviceRow, NewWalletAddressRow, NewWalletRow, NewWalletSubscriptionRow, SubscriptionAddressExcludeRow, WalletAddressRow, WalletRow, WalletSubscriptionRow};
use crate::repositories::{in_key_order, insert_in_batches};
use crate::schema::{devices, subscriptions_addresses_exclude, wallets, wallets_addresses, wallets_subscriptions};
use crate::sql_types::{ChainRow, DateTimeRow};
use crate::{DatabaseClient, DatabaseError, DieselResultExt};

#[derive(Debug, Clone, PartialEq)]
pub struct WalletRecord {
    pub id: i32,
    pub wallet_id: WalletId,
    pub wallet_type: WalletType,
    pub source: WalletSource,
}

impl WalletRecord {
    pub(crate) fn from_row(row: WalletRow) -> Self {
        Self {
            id: row.id,
            wallet_id: row.wallet_id.0,
            wallet_type: row.wallet_type.0,
            source: row.source.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewWallet {
    pub wallet_id: WalletId,
    pub wallet_type: WalletType,
    pub source: WalletSource,
}

impl NewWallet {
    fn as_row(&self) -> NewWalletRow {
        NewWalletRow {
            identifier: self.wallet_id.id(),
            wallet_type: self.wallet_type.into(),
            source: self.source.clone().into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletAddress {
    pub id: i32,
    pub address: String,
}

pub trait WalletsRepository {
    fn get_wallet_by_device_and_identifier(&mut self, device_id: i32, identifier: &str) -> Result<WalletRecord, DatabaseError>;
    fn get_wallet_by_id(&mut self, id: i32) -> Result<WalletRecord, DatabaseError>;
    fn get_wallets(&mut self, identifiers: Vec<String>) -> Result<Vec<WalletRecord>, DatabaseError>;
    fn add_wallets(&mut self, wallets: Vec<NewWallet>) -> Result<usize, DatabaseError>;
    fn add_wallet_addresses(&mut self, addresses: Vec<String>) -> Result<HashMap<String, i32>, DatabaseError>;
    fn get_or_create_wallet(&mut self, wallet: NewWallet) -> Result<WalletRecord, DatabaseError>;
    fn get_subscriptions(&mut self, device_id: i32) -> Result<Vec<(WalletRecord, ChainAddress)>, DatabaseError>;
    fn get_subscriptions_by_wallet_id(&mut self, device_id: i32, wallet_id: i32) -> Result<Vec<ChainAddress>, DatabaseError>;
    fn get_subscriptions_wallet_address_for_chain(&mut self, device_id: i32, wallet_id: i32, chain: Chain) -> Result<WalletAddress, DatabaseError>;
    fn get_devices_by_wallet_id(&mut self, wallet_id: i32) -> Result<Vec<Device>, DatabaseError>;
    fn get_devices_by_wallet_address(&mut self, wallet_id: i32, address_id: i32) -> Result<Vec<Device>, DatabaseError>;
    fn add_subscriptions(&mut self, device_id: i32, subscriptions: Vec<(i32, Chain, String)>) -> Result<usize, DatabaseError>;
    fn delete_subscriptions(&mut self, device_id: i32, subscriptions: Vec<(i32, Chain, String)>) -> Result<usize, DatabaseError>;
    fn delete_wallet_chains(&mut self, device_id: i32, wallet_id: i32, chains: Vec<Chain>) -> Result<usize, DatabaseError>;

    fn get_subscriptions_by_chain_addresses(&mut self, chain: Chain, addresses: Vec<String>) -> Result<Vec<DeviceSubscription>, DatabaseError>;
    fn add_subscriptions_exclude_addresses(&mut self, values: Vec<ChainAddress>) -> Result<usize, DatabaseError>;
}

pub(crate) fn wallet_row(client: &mut DatabaseClient, identifier: &str) -> Result<WalletRow, diesel::result::Error> {
    wallets::table.filter(wallets::identifier.eq(identifier)).select(WalletRow::as_select()).first(&mut client.connection)
}

pub(crate) fn wallet_addresses(client: &mut DatabaseClient, addresses: Vec<String>) -> Result<Vec<WalletAddressRow>, diesel::result::Error> {
    wallets_addresses::table.filter(wallets_addresses::address.eq_any(addresses)).select(WalletAddressRow::as_select()).load(&mut client.connection)
}

pub(crate) fn wallet_row_by_id(client: &mut DatabaseClient, id: i32) -> Result<WalletRow, DatabaseError> {
    wallets::table.filter(wallets::id.eq(id)).select(WalletRow::as_select()).first(&mut client.connection).or_not_found_internal(id.to_string())
}

pub(crate) fn delete_subscriptions_for_device_ids(client: &mut DatabaseClient, device_ids: Vec<i32>) -> Result<usize, diesel::result::Error> {
    diesel::delete(wallets_subscriptions::table).filter(wallets_subscriptions::device_id.eq_any(device_ids)).execute(&mut client.connection)
}

pub(crate) fn first_subscription_dates(client: &mut DatabaseClient, wallet_ids: Vec<i32>) -> Result<HashMap<i32, DateTime>, diesel::result::Error> {
    let rows = wallets_subscriptions::table
        .filter(wallets_subscriptions::wallet_id.eq_any(wallet_ids))
        .group_by(wallets_subscriptions::wallet_id)
        .select((wallets_subscriptions::wallet_id, min(wallets_subscriptions::created_at).assume_not_null()))
        .load::<(i32, DateTimeRow)>(&mut client.connection)?;
    Ok(rows.into_iter().map(|(wallet_id, created_at)| (wallet_id, created_at.into())).collect())
}

pub(crate) fn last_activity_date(client: &mut DatabaseClient, wallet_id: i32) -> Result<Option<DateTime>, diesel::result::Error> {
    let updated_at = wallets_subscriptions::table
        .inner_join(devices::table)
        .filter(wallets_subscriptions::wallet_id.eq(wallet_id))
        .select(max(devices::updated_at))
        .first::<Option<DateTimeRow>>(&mut client.connection)?;
    Ok(updated_at.map(Into::into))
}

pub(crate) fn device_multicoin_wallet_ids(client: &mut DatabaseClient, device_id: i32, chain: Chain) -> Result<Vec<i32>, diesel::result::Error> {
    let addresses = wallets_subscriptions::table
        .inner_join(wallets_addresses::table)
        .filter(wallets_subscriptions::device_id.eq(device_id))
        .filter(wallets_subscriptions::chain.eq(ChainRow::from(chain)))
        .select(wallets_addresses::address)
        .load::<String>(&mut client.connection)?;
    let identifiers = addresses.into_iter().map(|address| WalletId::Multicoin(address).id()).collect::<Vec<_>>();
    wallets::table.filter(wallets::identifier.eq_any(identifiers)).select(wallets::id).load(&mut client.connection)
}

impl WalletsRepository for DatabaseClient {
    fn get_wallet_by_device_and_identifier(&mut self, device_id: i32, identifier: &str) -> Result<WalletRecord, DatabaseError> {
        let row = wallets::table
            .inner_join(wallets_subscriptions::table.on(wallets_subscriptions::wallet_id.eq(wallets::id)))
            .filter(wallets::identifier.eq(identifier))
            .filter(wallets_subscriptions::device_id.eq(device_id))
            .select(WalletRow::as_select())
            .first(&mut self.connection)
            .or_not_found(identifier.to_string())?;
        Ok(WalletRecord::from_row(row))
    }

    fn get_wallet_by_id(&mut self, id: i32) -> Result<WalletRecord, DatabaseError> {
        Ok(WalletRecord::from_row(wallet_row_by_id(self, id)?))
    }

    fn get_wallets(&mut self, identifiers: Vec<String>) -> Result<Vec<WalletRecord>, DatabaseError> {
        let rows = wallets::table.filter(wallets::identifier.eq_any(identifiers)).select(WalletRow::as_select()).load(&mut self.connection)?;
        Ok(rows.into_iter().map(WalletRecord::from_row).collect())
    }

    fn add_wallets(&mut self, new_wallets: Vec<NewWallet>) -> Result<usize, DatabaseError> {
        let rows: Vec<NewWalletRow> = new_wallets.iter().map(NewWallet::as_row).collect();
        Ok(diesel::insert_into(wallets::table).values(&rows).on_conflict(wallets::identifier).do_nothing().execute(&mut self.connection)?)
    }

    fn get_or_create_wallet(&mut self, wallet: NewWallet) -> Result<WalletRecord, DatabaseError> {
        let wallet = wallet.as_row();
        let row = match wallet_row(self, &wallet.identifier) {
            Ok(existing) => existing,
            Err(diesel::result::Error::NotFound) => diesel::insert_into(wallets::table).values(&wallet).returning(WalletRow::as_returning()).get_result(&mut self.connection)?,
            Err(error) => return Err(error.into()),
        };
        Ok(WalletRecord::from_row(row))
    }

    fn get_subscriptions(&mut self, device_id: i32) -> Result<Vec<(WalletRecord, ChainAddress)>, DatabaseError> {
        let rows: Vec<(WalletRow, WalletSubscriptionRow, WalletAddressRow)> = wallets_subscriptions::table
            .inner_join(wallets::table)
            .inner_join(wallets_addresses::table)
            .filter(wallets_subscriptions::device_id.eq(device_id))
            .select((WalletRow::as_select(), WalletSubscriptionRow::as_select(), WalletAddressRow::as_select()))
            .load(&mut self.connection)?;
        Ok(rows
            .into_iter()
            .map(|(wallet, subscription, address)| (WalletRecord::from_row(wallet), ChainAddress::new(subscription.chain.0, address.address)))
            .collect())
    }

    fn get_subscriptions_by_wallet_id(&mut self, device_id: i32, wallet_id: i32) -> Result<Vec<ChainAddress>, DatabaseError> {
        let rows: Vec<(WalletSubscriptionRow, WalletAddressRow)> = wallets_subscriptions::table
            .inner_join(wallets_addresses::table)
            .filter(wallets_subscriptions::device_id.eq(device_id))
            .filter(wallets_subscriptions::wallet_id.eq(wallet_id))
            .select((WalletSubscriptionRow::as_select(), WalletAddressRow::as_select()))
            .load(&mut self.connection)?;
        Ok(rows.into_iter().map(|(subscription, address)| ChainAddress::new(subscription.chain.0, address.address)).collect())
    }

    fn get_subscriptions_wallet_address_for_chain(&mut self, device_id: i32, wallet_id: i32, chain: Chain) -> Result<WalletAddress, DatabaseError> {
        let row = wallets_subscriptions::table
            .inner_join(wallets_addresses::table)
            .filter(wallets_subscriptions::device_id.eq(device_id))
            .filter(wallets_subscriptions::wallet_id.eq(wallet_id))
            .filter(wallets_subscriptions::chain.eq(ChainRow::from(chain)))
            .select(WalletAddressRow::as_select())
            .first(&mut self.connection)
            .or_not_found_for::<WalletAddressRow>(chain.as_ref().to_string())?;
        Ok(WalletAddress { id: row.id, address: row.address })
    }

    fn get_devices_by_wallet_id(&mut self, wallet_id: i32) -> Result<Vec<Device>, DatabaseError> {
        let rows = wallets_subscriptions::table
            .inner_join(devices::table)
            .filter(wallets_subscriptions::wallet_id.eq(wallet_id))
            .select(DeviceRow::as_select())
            .distinct()
            .load(&mut self.connection)?;
        Ok(rows.iter().map(DeviceRow::as_primitive).collect())
    }

    fn get_devices_by_wallet_address(&mut self, wallet_id: i32, address_id: i32) -> Result<Vec<Device>, DatabaseError> {
        let rows = wallets_subscriptions::table
            .inner_join(devices::table)
            .filter(wallets_subscriptions::wallet_id.eq(wallet_id))
            .filter(wallets_subscriptions::address_id.eq(address_id))
            .select(DeviceRow::as_select())
            .distinct()
            .load(&mut self.connection)?;
        Ok(rows.iter().map(DeviceRow::as_primitive).collect())
    }

    fn add_wallet_addresses(&mut self, addresses: Vec<String>) -> Result<HashMap<String, i32>, DatabaseError> {
        if addresses.is_empty() {
            return Ok(HashMap::new());
        }
        let addresses = in_key_order(addresses, String::clone);
        let rows = addresses.iter().map(|address| NewWalletAddressRow { address: address.clone() }).collect::<Vec<_>>();
        diesel::insert_into(wallets_addresses::table).values(&rows).on_conflict(wallets_addresses::address).do_nothing().execute(&mut self.connection)?;
        Ok(wallet_addresses(self, addresses)?.into_iter().map(|row| (row.address, row.id)).collect())
    }

    fn add_subscriptions(&mut self, device_id: i32, subscriptions: Vec<(i32, Chain, String)>) -> Result<usize, DatabaseError> {
        let addresses = subscriptions.iter().map(|(_, _, address)| address.clone()).collect::<HashSet<_>>().into_iter().collect();
        let address_map = self.add_wallet_addresses(addresses)?;
        let rows: Vec<NewWalletSubscriptionRow> = subscriptions
            .into_iter()
            .map(|(wallet_id, chain, address)| NewWalletSubscriptionRow {
                wallet_id,
                device_id,
                chain: ChainRow::from(chain),
                address_id: address_map[&address],
            })
            .collect();

        Ok(insert_in_batches(&rows, |rows| {
            diesel::insert_into(wallets_subscriptions::table)
                .values(rows)
                .on_conflict((wallets_subscriptions::wallet_id, wallets_subscriptions::device_id, wallets_subscriptions::chain, wallets_subscriptions::address_id))
                .do_nothing()
                .execute(&mut self.connection)
        })?)
    }

    fn delete_subscriptions(&mut self, device_id: i32, subscriptions: Vec<(i32, Chain, String)>) -> Result<usize, DatabaseError> {
        if subscriptions.is_empty() {
            return Ok(0);
        }

        let removed = subscriptions.into_iter().collect::<HashSet<_>>();
        let ids = wallets_subscriptions::table
            .inner_join(wallets_addresses::table)
            .filter(wallets_subscriptions::device_id.eq(device_id))
            .select((wallets_subscriptions::id, wallets_subscriptions::wallet_id, wallets_subscriptions::chain, wallets_addresses::address))
            .load::<(i32, i32, ChainRow, String)>(&mut self.connection)?
            .into_iter()
            .filter_map(|(id, wallet_id, chain, address)| removed.contains(&(wallet_id, chain.0, address)).then_some(id))
            .collect::<Vec<_>>();
        Ok(diesel::delete(wallets_subscriptions::table.filter(wallets_subscriptions::id.eq_any(ids))).execute(&mut self.connection)?)
    }

    fn delete_wallet_chains(&mut self, device_id: i32, wallet_id: i32, chains: Vec<Chain>) -> Result<usize, DatabaseError> {
        let chain_rows: Vec<ChainRow> = chains.into_iter().map(ChainRow::from).collect();

        Ok(diesel::delete(wallets_subscriptions::table)
            .filter(wallets_subscriptions::device_id.eq(device_id))
            .filter(wallets_subscriptions::wallet_id.eq(wallet_id))
            .filter(wallets_subscriptions::chain.eq_any(chain_rows))
            .execute(&mut self.connection)?)
    }

    fn get_subscriptions_by_chain_addresses(&mut self, chain: Chain, addresses: Vec<String>) -> Result<Vec<DeviceSubscription>, DatabaseError> {
        let chain_row = ChainRow::from(chain);

        let rows: Vec<(WalletRow, WalletSubscriptionRow, WalletAddressRow, DeviceRow)> = wallets_subscriptions::table
            .inner_join(wallets::table)
            .inner_join(wallets_addresses::table)
            .inner_join(devices::table)
            .filter(wallets_subscriptions::chain.eq(chain_row))
            .filter(wallets_addresses::address.eq_any(&addresses))
            .filter(diesel::dsl::not(diesel::dsl::exists(
                subscriptions_addresses_exclude::table.filter(subscriptions_addresses_exclude::address.eq(wallets_addresses::address)),
            )))
            .select((WalletRow::as_select(), WalletSubscriptionRow::as_select(), WalletAddressRow::as_select(), DeviceRow::as_select()))
            .load(&mut self.connection)?;
        Ok(rows
            .into_iter()
            .map(|(wallet, subscription, address, device)| DeviceSubscription {
                wallet_row_id: wallet.id,
                device: device.as_primitive(),
                wallet_id: wallet.wallet_id.0,
                chain: subscription.chain.0,
                address: address.address,
            })
            .collect())
    }

    fn add_subscriptions_exclude_addresses(&mut self, values: Vec<ChainAddress>) -> Result<usize, DatabaseError> {
        let rows: Vec<SubscriptionAddressExcludeRow> = values
            .into_iter()
            .map(|value| SubscriptionAddressExcludeRow {
                address: value.address,
                chain: value.chain.into(),
            })
            .collect();
        Ok(diesel::insert_into(subscriptions_addresses_exclude::table).values(rows).on_conflict_do_nothing().execute(&mut self.connection)?)
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use std::collections::HashSet;

    use primitives::{Chain, ChainAddress};

    use crate::testkit::rewards_user_mock::RewardsUser;
    use crate::{ChainsRepository, Database, DatabaseError, NewWallet, WalletsRepository};

    #[tokio::test]
    async fn test_add_subscriptions_saves_more_than_one_insert() {
        Database::mock()
            .run(|client| {
                client.add_chains(vec![Chain::Bitcoin])?;
                let RewardsUser { device_id, wallet_id, .. } = RewardsUser::mock(client, "first")?;
                let subscriptions = (0..20_000).map(|index| (wallet_id, Chain::Bitcoin, index.to_string())).collect::<Vec<_>>();

                assert_eq!(client.add_subscriptions(device_id, subscriptions.clone())?, 20_000);
                assert_eq!(client.add_subscriptions(device_id, subscriptions)?, 0);
                Ok::<_, DatabaseError>(())
            })
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_get_devices_by_wallet_address() {
        Database::mock()
            .run(|client| {
                client.add_chains(vec![Chain::Bitcoin])?;
                let owner = RewardsUser::mock(client, "owner")?;
                let stranger = RewardsUser::mock(client, "stranger")?;
                client.add_subscriptions(stranger.device_id, vec![(owner.wallet_id, Chain::Bitcoin, "stranger".to_string())])?;
                let addresses = client.add_wallet_addresses(vec!["owner".to_string(), "stranger".to_string()])?;

                for address in ["owner", "stranger"] {
                    let devices = client.get_devices_by_wallet_address(owner.wallet_id, addresses[address])?;
                    assert_eq!(devices.into_iter().map(|device| device.id).collect::<Vec<_>>(), [address]);
                }
                Ok::<_, DatabaseError>(())
            })
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_delete_subscriptions() {
        Database::mock()
            .run(|client| {
                client.add_chains(vec![Chain::Bitcoin])?;
                let RewardsUser { device_id, wallet_id, .. } = RewardsUser::mock(client, "first")?;
                let second_wallet_id = client.get_or_create_wallet(NewWallet::mock("second"))?.id;
                let subscriptions = vec![
                    (wallet_id, Chain::Bitcoin, "shared".to_string()),
                    (wallet_id, Chain::Ethereum, "shared".to_string()),
                    (second_wallet_id, Chain::Ethereum, "shared".to_string()),
                    (second_wallet_id, Chain::Ethereum, "second".to_string()),
                ];
                assert_eq!(client.add_subscriptions(device_id, subscriptions.clone())?, 4);
                assert_eq!(client.add_subscriptions(device_id, subscriptions)?, 0);

                let removed = vec![
                    (wallet_id, Chain::Ethereum, "shared".to_string()),
                    (second_wallet_id, Chain::Ethereum, "second".to_string()),
                    (second_wallet_id, Chain::Bitcoin, "shared".to_string()),
                    (second_wallet_id, Chain::Ethereum, "unknown".to_string()),
                ];
                assert_eq!(client.delete_subscriptions(device_id, removed)?, 2);
                assert_eq!(client.get_subscriptions_by_wallet_id(device_id, second_wallet_id)?, [ChainAddress::new(Chain::Ethereum, "shared".to_string())]);
                assert_eq!(
                    client.get_subscriptions_by_wallet_id(device_id, wallet_id)?.into_iter().collect::<HashSet<_>>(),
                    HashSet::from([ChainAddress::new(Chain::Ethereum, "first".to_string()), ChainAddress::new(Chain::Bitcoin, "shared".to_string())])
                );
                Ok::<_, DatabaseError>(())
            })
            .await
            .unwrap();
    }
}
