use std::collections::{HashMap, HashSet};
use std::time::Duration;

use async_trait::async_trait;
use primitives::{Asset, AssetBalanceChange, AssetId, ChainAddress, ChartPeriod, PriceData, Transaction};
use storage::{AssetsRepository, BalancesChangesRepository, ChartResult, ChartsRepository, Database, DatabaseError, PricesRepository, TransactionsRepository, WalletsRepository};

pub(crate) struct PortfolioPrice {
    pub(crate) asset: Asset,
    pub(crate) price: f64,
    pub(crate) charts: Vec<ChartResult>,
}

#[async_trait]
pub(crate) trait Repository: Send + Sync {
    async fn get_portfolio_prices(&self, asset_ids: Vec<AssetId>, period: ChartPeriod, price_max_age: Duration) -> Result<Vec<Option<PortfolioPrice>>, DatabaseError>;
    async fn get_addresses(&self, device_id: i32, wallet_id: i32) -> Result<Vec<ChainAddress>, DatabaseError>;
    async fn get_transactions(&self, address: String) -> Result<Vec<Transaction>, DatabaseError>;
    async fn get_balance_changes(&self, addresses: Vec<String>) -> Result<Vec<AssetBalanceChange>, DatabaseError>;
    async fn set_balance_changes(&self, address: String, changes: Vec<AssetBalanceChange>, batch_size: usize) -> Result<usize, DatabaseError>;
    async fn get_outdated_balance_changes_addresses(&self, limit: usize) -> Result<Vec<ChainAddress>, DatabaseError>;
}

pub(crate) struct PostgresRepository {
    database: Database,
}

impl PostgresRepository {
    pub(crate) fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl Repository for PostgresRepository {
    async fn get_portfolio_prices(&self, asset_ids: Vec<AssetId>, period: ChartPeriod, price_max_age: Duration) -> Result<Vec<Option<PortfolioPrice>>, DatabaseError> {
        self.database
            .run(move |client| {
                let assets: HashMap<AssetId, Asset> = client.get_assets(asset_ids.clone())?.into_iter().map(|asset| (asset.id.clone(), asset)).collect();
                let prices: HashMap<AssetId, PriceData> = client.get_primary_prices(&asset_ids, price_max_age)?.into_iter().collect();
                let charts: HashMap<String, Vec<ChartResult>> = prices
                    .values()
                    .map(|price| price.id.id())
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .map(|price_id| {
                        let charts = client.get_charts(&price_id, &period).unwrap_or_default();
                        (price_id, charts)
                    })
                    .collect();
                Ok(asset_ids
                    .iter()
                    .map(|asset_id| {
                        let asset = assets.get(asset_id)?.clone();
                        let price = prices.get(asset_id)?;
                        let charts = charts.get(&price.id.id()).cloned().unwrap_or_default();
                        Some(PortfolioPrice { asset, price: price.price, charts })
                    })
                    .collect())
            })
            .await
    }

    async fn get_addresses(&self, device_id: i32, wallet_id: i32) -> Result<Vec<ChainAddress>, DatabaseError> {
        self.database.run(move |client| client.get_subscriptions_by_wallet_id(device_id, wallet_id)).await
    }

    async fn get_transactions(&self, address: String) -> Result<Vec<Transaction>, DatabaseError> {
        self.database.run(move |client| client.get_transactions_by_address(&address)).await
    }

    async fn get_balance_changes(&self, addresses: Vec<String>) -> Result<Vec<AssetBalanceChange>, DatabaseError> {
        self.database.run(move |client| client.get_balance_changes(addresses)).await
    }

    async fn set_balance_changes(&self, address: String, changes: Vec<AssetBalanceChange>, batch_size: usize) -> Result<usize, DatabaseError> {
        self.database.transaction(move |client| client.set_balance_changes(&address, changes, batch_size)).await
    }

    async fn get_outdated_balance_changes_addresses(&self, limit: usize) -> Result<Vec<ChainAddress>, DatabaseError> {
        self.database.run(move |client| client.get_outdated_balance_changes_addresses(limit)).await
    }
}
