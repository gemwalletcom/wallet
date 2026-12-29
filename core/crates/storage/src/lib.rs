use tokio::task::spawn_blocking;

pub mod database;
mod diff;
pub mod error;
pub(crate) mod models;
pub mod repositories;
pub(crate) mod schema;
pub(crate) mod sql_types;
#[cfg(any(test, debug_assertions))]
pub mod testkit;

diesel::allow_columns_to_appear_in_same_group_by_clause!(schema::wallets_addresses::address, schema::transactions::chain,);

pub use self::database::DatabaseClient;
pub use self::error::{DatabaseError, DieselResultExt};
pub use self::models::{ApiClientGrant, ApiClientResource, ApiClientScope};
pub use self::repositories::{
    api_clients_repository::ApiClientsRepository,
    assets_addresses_repository::AssetsAddressesRepository,
    assets_links_repository::AssetsLinksRepository,
    assets_repository::{AssetFilter, AssetUpdate, AssetsRepository},
    assets_usage_ranks_repository::AssetsUsageRanksRepository,
    balances_changes_repository::BalancesChangesRepository,
    chains_repository::ChainsRepository,
    charts_repository::{ChartFilter, ChartPoint, ChartResult, ChartsRepository},
    config_repository::ConfigRepository,
    devices_repository::{DeviceFilter, DeviceRecord, DeviceUpdate, DevicesRepository},
    features_repository::FeaturesRepository,
    fee_estimates_repository::FeeEstimatesRepository,
    fiat_repository::{FiatAssetFilter, FiatRepository, FiatTransactionFilter, FiatTransactionOwner, FiatTransactionRecord},
    migrations_repository::MigrationsRepository,
    nft_repository::{NftCollectionFilter, NftRepository},
    notifications_repository::{NewNotification, NotificationsRepository},
    parser_state_repository::{ParserState, ParserStateRepository},
    perpetuals_addresses_repository::PerpetualsAddressesRepository,
    perpetuals_repository::PerpetualsRepository,
    price_alerts_repository::{PriceAlertFilter, PriceAlertUpdate, PriceAlertsRepository},
    prices_providers_repository::PricesProvidersRepository,
    prices_repository::{AssetWithMarket, AssetsWithPricesFilter, PriceAsset, PriceFilter, PriceUpdate, PricesRepository},
    releases_repository::ReleasesRepository,
    rewards_redemptions_repository::{RedemptionFilter, RedemptionRecord, RedemptionUpdate, RewardsRedemptionsRepository},
    rewards_repository::{ReferralRecord, ReferralUseFactsRecord, ReferrerInfo, RewardIdentityRecord, RewardsEligibilityConfig, RewardsFilter, RewardsRecord, RewardsRepository, RewardsVerification},
    risk_signals_repository::{AbuseFacts, AbusePatterns, RiskSignalField, RiskSignalFilter, RiskSignalsRepository},
    scan_addresses_repository::ScanAddressesRepository,
    scan_detections_repository::ScanDetectionsRepository,
    scan_websites_repository::ScanWebsitesRepository,
    support_sessions_repository::SupportSessionsRepository,
    tag_repository::{AssetTagLink, PerpetualTagLink, Tag, TagRepository},
    transactions_perpetuals_repository::{TransactionPerpetualRecord, TransactionsPerpetualsRepository},
    transactions_repository::{TransactionFilter, TransactionUpdate, TransactionsRepository},
    transactions_swaps_repository::{TransactionSwapRecord, TransactionsSwapsRepository},
    wallets_repository::{NewWallet, WalletAddress, WalletRecord, WalletsRepository},
};

#[derive(Clone)]
pub struct Database(database::PgPool);

impl Database {
    pub fn new(database_url: &str, pool_size: u32) -> Result<Self, DatabaseError> {
        Ok(Self(database::create_pool(database_url, pool_size)?))
    }

    pub async fn run<T, E, F>(&self, operation: F) -> Result<T, E>
    where
        T: Send + 'static,
        E: From<DatabaseError> + Send + 'static,
        F: FnOnce(&mut DatabaseClient) -> Result<T, E> + Send + 'static,
    {
        let pool = self.0.clone();
        match spawn_blocking(move || operation(&mut DatabaseClient::from_pool(&pool)?)).await {
            Ok(result) => result,
            Err(error) => Err(DatabaseError::from(error).into()),
        }
    }

    pub async fn transaction<T, E, F>(&self, operation: F) -> Result<T, E>
    where
        T: Send + 'static,
        E: From<DatabaseError> + Send + 'static,
        F: FnOnce(&mut DatabaseClient) -> Result<T, E> + Send + 'static,
    {
        self.run(move |client| client.transaction(operation)).await
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use primitives::Chain;
    use tokio::join;

    use crate::{ChainsRepository, Database, DatabaseError, ParserStateRepository, WalletsRepository};

    #[tokio::test]
    async fn test_concurrent_writers() {
        let addresses = (0..5_000).map(|index| format!("0xconcurrent{index}")).collect::<Vec<_>>();
        let reversed = addresses.iter().rev().cloned().collect::<Vec<_>>();
        let write = |database: Database, addresses: Vec<String>| async move { database.run(move |client| client.add_wallet_addresses(addresses)).await };

        let (first, second) = join!(write(Database::mock(), addresses), write(Database::mock(), reversed));

        assert_eq!((first.unwrap().len(), second.unwrap().len()), (5_000, 5_000));
    }

    #[tokio::test]
    async fn test_transaction() {
        let database = Database::mock();
        database
            .run(|client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_parser_state(Chain::Ethereum, 12_000)
            })
            .await
            .unwrap();
        let initial = database.run(|client| client.get_parser_state(Chain::Ethereum)).await.unwrap().current_block;

        let rolled_back: Result<(), DatabaseError> = database
            .transaction(move |client| {
                client.set_parser_state_blocks(Chain::Ethereum, initial, initial + 100, initial + 100)?;
                Err(DatabaseError::Error("rollback".to_string()))
            })
            .await;

        assert!(rolled_back.is_err());
        assert_eq!(database.run(|client| client.get_parser_state(Chain::Ethereum)).await.unwrap().current_block, initial);

        database.transaction(move |client| client.set_parser_state_blocks(Chain::Ethereum, initial, initial + 100, initial + 100)).await.unwrap();

        assert_eq!(database.run(|client| client.get_parser_state(Chain::Ethereum)).await.unwrap().current_block, initial + 100);
    }

    #[tokio::test]
    async fn test_set_parser_state_blocks_keeps_changed_current_block() {
        let database = Database::mock();
        database
            .run(|client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Bitcoin])?;
                client.add_parser_state(Chain::Bitcoin, 600_000)
            })
            .await
            .unwrap();
        let initial = database.run(|client| client.get_parser_state(Chain::Bitcoin)).await.unwrap();

        let stale = database
            .run(move |client| client.set_parser_state_blocks(Chain::Bitcoin, initial.current_block + 1, initial.current_block + 50, initial.latest_block + 50))
            .await
            .unwrap();

        assert_eq!(stale, 0);
        assert_eq!(database.run(|client| client.get_parser_state(Chain::Bitcoin)).await.unwrap(), initial);
    }
}
