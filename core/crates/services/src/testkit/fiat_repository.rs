use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use primitives::{Asset, AssetId, Chain, DateTime, Device, FiatAsset, FiatProvider, FiatProviderCountry, FiatProviderName, FiatTransaction, FiatTransactionUpdate, WalletId};
use storage::{AssetFilter, AssetUpdate, DatabaseError, FiatAssetFilter, FiatTransactionRecord, WalletAddress};

use crate::fiat::repository::{NotificationContext, PurchaseContext, QuoteContext, Repository};

#[derive(Default)]
pub(crate) struct MemoryFiatRepository {
    records: Mutex<Vec<FiatTransactionRecord>>,
    addresses: HashMap<Chain, WalletAddress>,
    devices: HashMap<(i32, i32), Vec<Device>>,
}

impl MemoryFiatRepository {
    pub(crate) fn with_address(mut self, chain: Chain, address: &str) -> Self {
        self.addresses.insert(chain, WalletAddress { id: 1, address: address.to_string() });
        self
    }

    pub(crate) fn with_device(mut self, wallet_row_id: i32, address_id: i32, device: Device) -> Self {
        self.devices.entry((wallet_row_id, address_id)).or_default().push(device);
        self
    }
}

#[async_trait]
impl Repository for MemoryFiatRepository {
    async fn get_wallet_fiat_transactions(&self, _device_row_id: i32, _wallet_id: i32) -> Result<Vec<FiatTransaction>, DatabaseError> {
        Ok(vec![])
    }

    async fn get_device_fiat_transactions(&self, _device_id: String) -> Result<Vec<FiatTransaction>, DatabaseError> {
        Ok(vec![])
    }

    async fn get_asset(&self, asset_id: AssetId) -> Result<Asset, DatabaseError> {
        Err(DatabaseError::not_found("Asset", asset_id.to_string()))
    }

    async fn get_quote_context(&self, _asset_id: AssetId, _country_code: &str) -> Result<QuoteContext, DatabaseError> {
        Ok(QuoteContext {
            countries: vec![],
            fiat_assets: vec![],
            providers: vec![],
        })
    }

    async fn get_fiat_providers(&self) -> Result<Vec<FiatProvider>, DatabaseError> {
        Ok(vec![])
    }

    async fn add_fiat_transaction(&self, transaction: FiatTransaction, _device_id: i32, wallet_id: i32, address_id: i32) -> Result<usize, DatabaseError> {
        self.records.lock().unwrap().push(FiatTransactionRecord {
            wallet_id,
            address_id,
            asset_id: transaction.asset_id,
            transaction_type: transaction.transaction_type,
            provider: transaction.provider,
            provider_transaction_id: transaction.provider_transaction_id,
            status: transaction.status,
            value: Some(transaction.value.to_string()),
            transaction_hash: transaction.transaction_hash,
            quote_id: transaction.id,
        });
        Ok(1)
    }

    async fn get_purchase_context(&self, _provider: FiatProviderName, asset_code: &str, _wallet_address: &str) -> Result<PurchaseContext, DatabaseError> {
        Err(DatabaseError::not_found("FiatAsset", asset_code))
    }

    async fn get_subscription_address(&self, _device_id: i32, _wallet_id: i32, chain: Chain) -> Result<WalletAddress, DatabaseError> {
        self.addresses.get(&chain).cloned().ok_or_else(|| DatabaseError::not_found("WalletAddress", chain.as_ref()))
    }

    async fn get_asset_ids(&self, _filters: Vec<AssetFilter>) -> Result<Vec<AssetId>, DatabaseError> {
        Ok(vec![])
    }

    async fn get_fiat_asset_ids(&self, _filters: Vec<FiatAssetFilter>) -> Result<Vec<AssetId>, DatabaseError> {
        Ok(vec![])
    }

    async fn update_assets(&self, _filters: Vec<AssetFilter>, _updates: Vec<AssetUpdate>) -> Result<usize, DatabaseError> {
        Ok(0)
    }

    async fn set_popular_assets_tag(&self, _tag: String, _since: DateTime, _limit: i64) -> Result<usize, DatabaseError> {
        Ok(0)
    }

    async fn update_payment_methods(&self, _provider: FiatProviderName, _payment_methods: serde_json::Value) -> Result<usize, DatabaseError> {
        Ok(0)
    }

    async fn set_fiat_assets(&self, _provider: FiatProviderName, _assets: Vec<FiatAsset>) -> Result<usize, DatabaseError> {
        Ok(0)
    }

    async fn set_countries(&self, _provider: FiatProviderName, _countries: Vec<FiatProviderCountry>) -> Result<usize, DatabaseError> {
        Ok(0)
    }

    async fn update_fiat_transaction(&self, provider: FiatProviderName, update: FiatTransactionUpdate) -> Result<(FiatTransactionRecord, FiatTransactionRecord), DatabaseError> {
        let mut records = self.records.lock().unwrap();
        let record = records
            .iter_mut()
            .find(|record| record.provider == provider && record.provider_transaction_id.as_ref() == Some(&update.transaction_id))
            .ok_or_else(|| DatabaseError::not_found("FiatTransaction", update.transaction_id))?;
        let previous = record.clone();
        record.status = update.status;
        Ok((previous, record.clone()))
    }

    async fn get_notification_context(&self, asset_id: AssetId, wallet_row_id: i32, address_id: i32) -> Result<NotificationContext, DatabaseError> {
        Ok(NotificationContext {
            asset: Asset::from_chain(asset_id.chain),
            wallet_id: WalletId::Multicoin(String::new()),
            devices: self.devices.get(&(wallet_row_id, address_id)).cloned().unwrap_or_default(),
        })
    }
}
