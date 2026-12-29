use std::error::Error;
use std::sync::Arc;

use primitives::{AssetId, DateTime, Transaction, TransactionId, TransactionsResponse, WalletId};

use super::repository::{Repository, WalletTransactionsQuery};

pub struct TransactionsClient {
    repository: Arc<dyn Repository>,
}

impl TransactionsClient {
    pub(crate) fn new(repository: Arc<dyn Repository>) -> Self {
        Self { repository }
    }

    pub async fn get_transactions_by_wallet_id(
        &self,
        device_id: &str,
        device_row_id: i32,
        wallet_id: i32,
        asset_id: Option<AssetId>,
        since: Option<DateTime>,
        limit: usize,
        offset: usize,
    ) -> Result<TransactionsResponse, Box<dyn Error + Send + Sync>> {
        let query = WalletTransactionsQuery {
            device_id: device_id.to_string(),
            device_row_id,
            wallet_id,
            asset_id,
            since,
            limit,
            offset,
        };
        Ok(self.repository.get_wallet_transactions(query).await?)
    }

    pub async fn get_transactions_by_ids(&self, device_row_id: i32, wallet_id: &WalletId, ids: Vec<TransactionId>) -> Result<TransactionsResponse, Box<dyn Error + Send + Sync>> {
        Ok(self.repository.get_wallet_transactions_by_ids(device_row_id, wallet_id.clone(), ids).await?)
    }

    pub async fn get_transactions_by_device_id(&self, device_id: &str) -> Result<TransactionsResponse, Box<dyn Error + Send + Sync>> {
        Ok(self.repository.get_device_transactions(device_id.to_string()).await?)
    }

    pub async fn get_transaction_by_wallet_id(&self, device_row_id: i32, wallet_id: i32, id: &TransactionId) -> Result<Transaction, Box<dyn Error + Send + Sync>> {
        let (addresses, transaction) = self.repository.get_wallet_transaction(device_row_id, wallet_id, id.clone()).await?;
        Ok(transaction.finalize(addresses).without_utxo())
    }

    pub async fn get_transactions_by_hash(&self, hash: &str) -> Result<Vec<Transaction>, Box<dyn Error + Send + Sync>> {
        Ok(self.repository.get_transactions_by_hash(hash.to_string()).await?)
    }
}
