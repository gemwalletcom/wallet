use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use primitives::{AssetBalanceChange, AssetId, ChainAddress, ChartPeriod, Transaction};
use storage::DatabaseError;

use crate::portfolio::repository::{PortfolioPrice, Repository};

#[derive(Default)]
pub(crate) struct MemoryPortfolioRepository {
    prices: Mutex<Vec<Option<PortfolioPrice>>>,
    transactions: Vec<Transaction>,
    changes: Mutex<Vec<AssetBalanceChange>>,
}

impl MemoryPortfolioRepository {
    pub(crate) fn with_prices(self, prices: Vec<Option<PortfolioPrice>>) -> Self {
        Self { prices: Mutex::new(prices), ..self }
    }

    pub(crate) fn with_transactions(self, transactions: Vec<Transaction>) -> Self {
        Self { transactions, ..self }
    }

    pub(crate) fn stored_changes(&self) -> Vec<AssetBalanceChange> {
        self.changes.lock().unwrap().clone()
    }
}

#[async_trait]
impl Repository for MemoryPortfolioRepository {
    async fn get_portfolio_prices(&self, _asset_ids: Vec<AssetId>, _period: ChartPeriod, _price_max_age: Duration) -> Result<Vec<Option<PortfolioPrice>>, DatabaseError> {
        Ok(std::mem::take(&mut *self.prices.lock().unwrap()))
    }

    async fn get_addresses(&self, _device_id: i32, _wallet_id: i32) -> Result<Vec<ChainAddress>, DatabaseError> {
        Ok(vec![])
    }

    async fn get_transactions(&self, _address: String) -> Result<Vec<Transaction>, DatabaseError> {
        Ok(self.transactions.clone())
    }

    async fn get_balance_changes(&self, _addresses: Vec<String>) -> Result<Vec<AssetBalanceChange>, DatabaseError> {
        Ok(self.stored_changes())
    }

    async fn set_balance_changes(&self, _address: String, changes: Vec<AssetBalanceChange>, _batch_size: usize) -> Result<usize, DatabaseError> {
        let count = changes.len();
        *self.changes.lock().unwrap() = changes;
        Ok(count)
    }

    async fn get_outdated_balance_changes_addresses(&self, _limit: usize) -> Result<Vec<ChainAddress>, DatabaseError> {
        Ok(vec![])
    }
}
