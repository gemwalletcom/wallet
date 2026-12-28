use std::error::Error;

use primitives::{AssetId, Chain, ChainAddress, NFTAssetId, PriceId, TransactionId, TransactionIdRequest};

use crate::{
    ChainAddressPayload, ExchangeName, FetchAssetAssociationsPayload, FetchAssetsPayload, FetchBlocksPayload, FetchListPayload, FetchNFTAssetPayload, FetchPricesPayload, FiatWebhookPayload, InAppNotificationPayload,
    NotificationsFailedPayload, NotificationsPayload, PricesPayload, QueueName, RewardsNotificationPayload, RewardsRedemptionPayload, StreamProducer, SupportWebhookPayload, TransactionsPayload, WalletStreamPayload,
};

#[async_trait::async_trait]
pub trait StreamProducerQueue: Send + Sync {
    async fn publish_fetch_assets(&self, asset_ids: Vec<AssetId>) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_asset_status(&self, asset_id: AssetId) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_asset_associations(&self, payload: FetchAssetAssociationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_nft_asset(&self, asset_id: NFTAssetId) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_nft_assets(&self, asset_ids: Vec<NFTAssetId>) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_prices(&self, payload: FetchPricesPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_list(&self, payload: FetchListPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_prices_assets(&self, asset_ids: Vec<AssetId>) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_transactions(&self, transactions: Vec<TransactionIdRequest>) -> Result<usize, Box<dyn Error + Send + Sync>>;
    async fn publish_transactions(&self, payload: TransactionsPayload) -> Result<usize, Box<dyn Error + Send + Sync>>;
    async fn publish_notifications_transactions(&self, payload: Vec<NotificationsPayload>) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_notifications_price_alerts(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_notifications_observers(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_notifications_support(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_notifications_fiat_purchase(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_notifications_rewards(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_rewards_events(&self, payload: Vec<RewardsNotificationPayload>) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_rewards_redemption(&self, payload: RewardsRedemptionPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_notifications_failed(&self, payload: NotificationsFailedPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_prices(&self, payload: PricesPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_blocks(&self, chain: Chain, blocks: &[u64]) -> Result<(), Box<dyn Error + Send + Sync>>;
    async fn publish_new_addresses(&self, payload: Vec<ChainAddressPayload>) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_balance_changes(&self, addresses: Vec<ChainAddress>) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_in_app_notifications(&self, payload: Vec<InAppNotificationPayload>) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_wallet_stream_events(&self, payload: Vec<WalletStreamPayload>) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_support_webhook(&self, payload: SupportWebhookPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_pending_transaction(&self, transaction_id: TransactionId) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fiat_webhook(&self, payload: FiatWebhookPayload) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_referral_transaction(&self, queue: QueueName, transaction_id: TransactionId) -> Result<bool, Box<dyn Error + Send + Sync>>;
    async fn publish_fetch_prices_metadata(&self, price_id: PriceId) -> Result<bool, Box<dyn Error + Send + Sync>>;
}

#[async_trait::async_trait]
impl StreamProducerQueue for StreamProducer {
    async fn publish_fetch_assets(&self, asset_ids: Vec<AssetId>) -> Result<bool, Box<dyn Error + Send + Sync>> {
        for asset_id in &asset_ids {
            let payload = FetchAssetsPayload::new(asset_id.clone());
            self.publish(QueueName::FetchAssets, &payload).await?;
        }
        Ok(true)
    }

    async fn publish_fetch_asset_status(&self, asset_id: AssetId) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::FetchAssetStatus, &asset_id).await
    }

    async fn publish_fetch_asset_associations(&self, payload: FetchAssetAssociationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::FetchAssetAssociations, &payload).await
    }

    async fn publish_fetch_nft_asset(&self, asset_id: NFTAssetId) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::FetchNFTCollectionAssets, &FetchNFTAssetPayload::new(asset_id)).await
    }

    async fn publish_fetch_nft_assets(&self, asset_ids: Vec<NFTAssetId>) -> Result<bool, Box<dyn Error + Send + Sync>> {
        for asset_id in asset_ids {
            self.publish_fetch_nft_asset(asset_id).await?;
        }
        Ok(true)
    }

    async fn publish_fetch_prices(&self, payload: FetchPricesPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::FetchPrices, &payload).await
    }

    async fn publish_fetch_list(&self, payload: FetchListPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::FetchLists, &payload).await
    }

    async fn publish_fetch_prices_assets(&self, asset_ids: Vec<AssetId>) -> Result<bool, Box<dyn Error + Send + Sync>> {
        for asset_id in asset_ids {
            let payload = FetchPricesPayload::AssetId(asset_id);
            self.publish(QueueName::FetchPrices, &payload).await?;
        }
        Ok(true)
    }

    async fn publish_fetch_transactions(&self, transactions: Vec<TransactionIdRequest>) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let count = transactions.len();
        for transaction in transactions {
            self.publish_with_routing_key(QueueName::FetchTransactions, transaction.chain.as_ref(), &transaction).await?;
        }
        Ok(count)
    }

    async fn publish_transactions(&self, payload: TransactionsPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let count = payload.transactions.len();
        if count == 0 {
            return Ok(0);
        }
        self.publish_with_routing_key(QueueName::StoreTransactions, payload.chain.as_ref(), &payload).await?;
        Ok(count)
    }

    async fn publish_notifications_transactions(&self, payload: Vec<NotificationsPayload>) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let payload: Vec<NotificationsPayload> = payload.into_iter().filter(|p| !p.notifications.is_empty()).collect();
        if payload.is_empty() {
            return Ok(true);
        }
        self.publish_batch(QueueName::NotificationsTransactions, &payload).await
    }

    async fn publish_notifications_price_alerts(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.notifications.is_empty() {
            return Ok(true);
        }
        self.publish(QueueName::NotificationsPriceAlerts, &payload).await
    }

    async fn publish_notifications_observers(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.notifications.is_empty() {
            return Ok(true);
        }
        self.publish(QueueName::NotificationsObservers, &payload).await
    }

    async fn publish_notifications_support(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.notifications.is_empty() {
            return Ok(true);
        }
        self.publish(QueueName::NotificationsSupport, &payload).await
    }

    async fn publish_notifications_fiat_purchase(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.notifications.is_empty() {
            return Ok(true);
        }
        self.publish(QueueName::NotificationsFiatPurchase, &payload).await
    }

    async fn publish_notifications_rewards(&self, payload: NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.notifications.is_empty() {
            return Ok(true);
        }
        self.publish(QueueName::NotificationsRewards, &payload).await
    }

    async fn publish_rewards_events(&self, payload: Vec<RewardsNotificationPayload>) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.is_empty() {
            return Ok(true);
        }
        self.publish_batch(QueueName::RewardsEvents, &payload).await
    }

    async fn publish_rewards_redemption(&self, payload: RewardsRedemptionPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::RewardsRedemptions, &payload).await
    }

    async fn publish_notifications_failed(&self, payload: NotificationsFailedPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.failures.is_empty() {
            return Ok(true);
        }
        self.publish(QueueName::NotificationsFailed, &payload).await
    }

    async fn publish_prices(&self, payload: PricesPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.prices.is_empty() {
            return Ok(true);
        }
        self.publish(QueueName::StorePrices, &payload).await
    }

    async fn publish_blocks(&self, chain: Chain, blocks: &[u64]) -> Result<(), Box<dyn Error + Send + Sync>> {
        for block in blocks {
            let payload = FetchBlocksPayload::new(chain, *block);
            self.publish_with_routing_key(QueueName::FetchBlocks, chain.as_ref(), &payload).await?;
        }
        Ok(())
    }

    async fn publish_new_addresses(&self, payload: Vec<ChainAddressPayload>) -> Result<bool, Box<dyn Error + Send + Sync>> {
        for item in &payload {
            self.publish_to_exchange_with_routing_key(ExchangeName::NewAddresses, item.value.chain.as_ref(), item).await?;
        }
        Ok(true)
    }

    async fn publish_fetch_balance_changes(&self, addresses: Vec<ChainAddress>) -> Result<bool, Box<dyn Error + Send + Sync>> {
        for address in addresses {
            let payload = ChainAddressPayload::from(address);
            self.publish_with_routing_key(QueueName::FetchBalanceChanges, payload.value.chain.as_ref(), &payload).await?;
        }
        Ok(true)
    }

    async fn publish_in_app_notifications(&self, payload: Vec<InAppNotificationPayload>) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.is_empty() {
            return Ok(true);
        }
        self.publish_batch(QueueName::NotificationsInApp, &payload).await
    }

    async fn publish_wallet_stream_events(&self, payload: Vec<WalletStreamPayload>) -> Result<bool, Box<dyn Error + Send + Sync>> {
        if payload.is_empty() {
            return Ok(true);
        }
        self.publish_batch(QueueName::WalletStreamEvents, &payload).await
    }

    async fn publish_support_webhook(&self, payload: SupportWebhookPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::SupportWebhooks, &payload).await
    }

    async fn publish_pending_transaction(&self, transaction_id: TransactionId) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::StorePendingTransactions, &transaction_id).await
    }

    async fn publish_fiat_webhook(&self, payload: FiatWebhookPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::FiatOrderWebhooks, &payload).await
    }

    async fn publish_referral_transaction(&self, queue: QueueName, transaction_id: TransactionId) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(queue, &transaction_id).await
    }

    async fn publish_fetch_prices_metadata(&self, price_id: PriceId) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.publish(QueueName::FetchPricesMetadata, &price_id).await
    }
}
