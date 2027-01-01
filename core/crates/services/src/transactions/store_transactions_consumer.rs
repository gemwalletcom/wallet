use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use std::{collections::HashMap, error::Error};

use cacher::{CacherClient, NftAssetIdsCacher};
use futures::{StreamExt, TryStreamExt, stream};
use gem_tracing::info_with_fields;
use nft::NFTChain;
use number_formatter::BigNumberFormatter;
use primitives::known_assets::HYPERCORE_PERPETUAL_USDC;
use primitives::{AssetAddress, AssetIdVecExt, AssetPriceMetadata, Chain, DateTime, DeviceSubscription, NFTAssetId, Transaction, TransactionId, TransactionState, TransactionType};
use storage::AssetFilter;
use streamer::{AssetId, NotificationsPayload, QueueName, StreamProducerQueue, TransactionNotificationType, TransactionsPayload, WalletStreamEvent, WalletStreamPayload, consumer::MessageConsumer};
use swapper::SwapperProvider;
use swapper::cross_chain::{self, DepositAddressMap, SendAddressMap};

use super::StoreTransactionsConsumerConfig;
use super::SwapVaultAddressClient;
use super::TransactionStoreMetrics;
use super::repository::Repository;
use crate::assets::AssetsClient;
use crate::notifications::Pusher;
use crate::subscriptions::SubscriptionLookup;
use push_notification::GorushNotification;

const CROSS_CHAIN_SOURCE_TYPES: [TransactionType; 3] = [TransactionType::Transfer, TransactionType::SmartContractCall, TransactionType::Swap];

pub struct StoreTransactionsConsumer {
    pub(crate) repository: Arc<dyn Repository>,
    pub cacher: CacherClient,
    pub assets: AssetsClient,
    pub stream_producer: Arc<dyn StreamProducerQueue>,
    pub pusher: Pusher,
    pub config: StoreTransactionsConsumerConfig,
    pub vault_client: SwapVaultAddressClient,
    pub(crate) subscription_lookup: Arc<SubscriptionLookup>,
    pub metrics: Arc<dyn TransactionStoreMetrics>,
}

impl MessageConsumer<TransactionsPayload, usize> for StoreTransactionsConsumer {
    async fn should_consume(&self, _payload: &TransactionsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        Ok(true)
    }

    async fn consume(&self, payload: TransactionsPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let referral_transactions = payload.transactions.iter().filter(|transaction| referral_processing_queue(transaction).is_some()).cloned().collect();
        let notification_type = payload.notification_type.clone();
        let is_notify_devices = payload.should_notify_devices();
        let count = self.store_subscribed_transactions(&self.config, payload).await?;
        self.store_referral_transactions(&self.config, referral_transactions, &notification_type, is_notify_devices).await?;
        Ok(count)
    }
}

impl StoreTransactionsConsumer {
    async fn store_subscribed_transactions(&self, config: &StoreTransactionsConsumerConfig, payload: TransactionsPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let is_notify_devices = payload.should_notify_devices();
        let subscriptions = self.get_subscriptions(payload.chain, &payload.transactions).await?;
        if subscriptions.is_empty() {
            info_with_fields!("transaction storage skipped", chain = payload.chain.as_ref(), stage = "subscriptions", transactions = payload.transactions.len());
            return Ok(0);
        }

        let send_addresses = self.vault_client.get_send_address_map().await?;
        let transactions = Self::subscribed_transactions_for_storage(config, payload.transactions, &subscriptions, &send_addresses);
        let deposit_addresses = self.vault_client.get_deposit_address_map(&transactions).await?;
        let transactions = Self::transactions_for_storage(transactions, &deposit_addresses, &send_addresses, &payload.notification_type);
        if transactions.is_empty() {
            info_with_fields!("transaction storage skipped", chain = payload.chain.as_ref(), stage = "transaction_filters", subscriptions = subscriptions.len());
            return Ok(0);
        }
        self.vault_client.add_deposit_ids(in_transit_deposit_ids(&transactions, &deposit_addresses)).await?;

        let assets = self.get_existing_assets_and_queue_missing(config, &transactions).await?;
        let subscribed_transactions = Self::subscribed_transactions(config, &subscriptions, &transactions, &assets);
        let transactions_map = subscribed_transactions.iter().map(|(_, transaction)| (transaction.id.clone(), (*transaction).clone())).collect::<HashMap<_, _>>();
        if transactions_map.is_empty() {
            info_with_fields!("transaction storage skipped", chain = payload.chain.as_ref(), stage = "asset_filters", transactions = transactions.len(), assets = assets.len());
            return Ok(0);
        }
        let assets_addresses = Self::assets_addresses(&subscribed_transactions, &assets);

        let transaction_count = transactions_map.len();
        let inserted_transaction_ids = self.upsert_transactions(transactions_map.values().cloned().collect(), config.batch_size, is_notify_devices).await?;
        let publishable_transactions = transactions_map
            .values()
            .filter(|transaction| should_publish_transaction(&payload.notification_type, inserted_transaction_ids.contains(&transaction.id)))
            .collect::<Vec<_>>();

        self.cacher.add_active_addresses(payload.chain, &perpetual_traders(&subscribed_transactions, is_notify_devices)).await?;
        self.cacher.remove_asset_ids(payload.chain, &nft_owners(&subscribed_transactions)).await?;

        let notifications = self.get_notifications(config, &subscriptions, &publishable_transactions, &assets, is_notify_devices, &send_addresses).await?;
        let wallet_events = Self::wallet_events(&subscriptions, &subscribed_transactions, &publishable_transactions);

        if !assets_addresses.is_empty() {
            self.assets.add_asset_addresses(assets_addresses).await?;
        }
        self.stream_producer.publish_notifications_transactions(notifications).await?;
        self.stream_producer.publish_wallet_stream_events(wallet_events).await?;

        Ok(transaction_count)
    }

    async fn store_referral_transactions(
        &self,
        config: &StoreTransactionsConsumerConfig,
        transactions: Vec<Transaction>,
        notification_type: &TransactionNotificationType,
        is_notify_devices: bool,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        if transactions.is_empty() {
            return Ok(());
        }
        let (deposit_addresses, send_addresses) = tokio::try_join!(self.vault_client.get_deposit_address_map(&transactions), self.vault_client.get_send_address_map())?;
        let transactions = Self::transactions_for_storage(transactions, &deposit_addresses, &send_addresses, notification_type);
        if transactions.is_empty() {
            return Ok(());
        }
        self.vault_client.add_deposit_ids(in_transit_deposit_ids(&transactions, &deposit_addresses)).await?;
        let asset_ids: Vec<AssetId> = transactions.iter().flat_map(Transaction::asset_ids).collect::<HashSet<_>>().into_iter().collect();
        let existing_ids = self.repository.get_assets(asset_ids.clone()).await?.into_iter().map(|asset| asset.id).collect::<HashSet<_>>();
        self.stream_producer.publish_fetch_assets(asset_ids.into_iter().filter(|id| !existing_ids.contains(id)).collect()).await?;

        let transactions = transactions.into_iter().filter(|transaction| transaction.asset_ids().iter().all(|id| existing_ids.contains(id))).collect::<Vec<_>>();
        let referrals = transactions.iter().filter_map(|transaction| Some((referral_processing_queue(transaction)?, transaction.id.clone()))).collect::<Vec<_>>();
        self.upsert_transactions(transactions, config.batch_size, is_notify_devices).await?;
        for (queue, transaction_id) in referrals {
            self.stream_producer.publish_referral_transaction(queue, transaction_id).await?;
        }
        Ok(())
    }

    async fn get_subscriptions(&self, chain: Chain, transactions: &[Transaction]) -> Result<Vec<DeviceSubscription>, Box<dyn Error + Send + Sync>> {
        let addresses = transactions.iter().flat_map(Transaction::addresses).collect();
        self.subscription_lookup.get(chain, addresses).await
    }

    fn subscribed_transactions_for_storage(config: &StoreTransactionsConsumerConfig, transactions: Vec<Transaction>, subscriptions: &[DeviceSubscription], send_addresses: &SendAddressMap) -> Vec<Transaction> {
        let subscription_addresses = subscriptions.iter().map(|subscription| subscription.address.clone()).collect::<Vec<_>>();
        transactions
            .into_iter()
            .filter(|transaction| config.should_store_transaction(transaction, &subscription_addresses))
            .filter(|transaction| {
                transaction
                    .addresses()
                    .iter()
                    .any(|address| subscription_addresses.contains(address) && !cross_chain::is_received_from_vault(transaction, address, send_addresses))
            })
            .map(|transaction| transaction.with_asset_transfers_for(&subscription_addresses))
            .collect()
    }

    async fn get_existing_assets_and_queue_missing(&self, config: &StoreTransactionsConsumerConfig, transactions: &[Transaction]) -> Result<HashMap<AssetId, AssetPriceMetadata>, Box<dyn Error + Send + Sync>> {
        let asset_ids: Vec<AssetId> = transactions.iter().flat_map(Transaction::asset_ids).collect::<HashSet<_>>().into_iter().collect();
        let nft_asset_ids: Vec<NFTAssetId> = transactions.iter().filter_map(Transaction::nft_asset_id).collect::<HashSet<_>>().into_iter().collect();

        let ((existing_assets, missing_assets), missing_nft_assets) = tokio::try_join!(
            self.get_existing_and_missing_assets(asset_ids, config.primary_price_max_age),
            self.get_missing_nft_assets(Self::supported_nft_asset_ids(nft_asset_ids)),
        )?;

        self.stream_producer.publish_fetch_assets(missing_assets).await?;
        self.stream_producer.publish_fetch_nft_assets(missing_nft_assets).await?;

        Ok(existing_assets.into_iter().map(|asset| (asset.asset.asset.id.clone(), asset)).collect())
    }

    fn subscribed_transactions<'a>(
        config: &StoreTransactionsConsumerConfig,
        subscriptions: &'a [DeviceSubscription],
        transactions: &'a [Transaction],
        assets: &HashMap<AssetId, AssetPriceMetadata>,
    ) -> Vec<(&'a DeviceSubscription, &'a Transaction)> {
        subscriptions
            .iter()
            .flat_map(|subscription| transactions.iter().map(move |transaction| (subscription, transaction)))
            .filter(|(subscription, transaction)| Self::is_subscription_transaction(subscription, transaction))
            .filter(|(_, transaction)| transaction.asset_ids().iter().all(|id| assets.get(id).is_some_and(|asset| asset.asset.is_enabled_for_transactions())))
            .filter(|(subscription, transaction)| {
                let wallet_transaction = transaction.finalize(vec![subscription.address.clone()]);
                let is_unsigned_transfer =
                    wallet_transaction.transaction_type == TransactionType::Transfer && !transaction.is_sent(wallet_transaction.from.clone()) && subscriptions.iter().any(|subscription| subscription.address == wallet_transaction.from);
                assets
                    .get(&wallet_transaction.asset_id)
                    .is_some_and(|asset_price| !(is_unsigned_transfer && asset_price.price.is_none()) && !config.is_transaction_insufficient_amount(&wallet_transaction, &asset_price.asset.asset, asset_price.price, config.min_amount_usd))
            })
            .collect()
    }

    fn is_subscription_transaction(subscription: &DeviceSubscription, transaction: &Transaction) -> bool {
        let assets_addresses = transaction.assets_addresses();
        if assets_addresses.is_empty() {
            return transaction.addresses().contains(&subscription.address);
        }
        assets_addresses.iter().any(|asset_address| asset_address.address == subscription.address)
    }

    fn assets_addresses(subscribed_transactions: &[(&DeviceSubscription, &Transaction)], assets: &HashMap<AssetId, AssetPriceMetadata>) -> Vec<AssetAddress> {
        subscribed_transactions
            .iter()
            .flat_map(|(subscription, transaction)| {
                let assets_addresses = if Self::should_store_asset_addresses(transaction) {
                    transaction.assets_addresses_with_fee()
                } else {
                    transaction.refund_asset_address().into_iter().collect()
                };
                assets_addresses.into_iter().filter(|address| address.address == subscription.address).filter(|address| assets.contains_key(&address.asset_id))
            })
            .collect::<HashSet<_>>()
            .into_iter()
            .collect()
    }

    async fn get_notifications(
        &self,
        config: &StoreTransactionsConsumerConfig,
        subscriptions: &[DeviceSubscription],
        publishable_transactions: &[&Transaction],
        assets: &HashMap<AssetId, AssetPriceMetadata>,
        is_notify_devices: bool,
        send_addresses: &SendAddressMap,
    ) -> Result<Vec<NotificationsPayload>, Box<dyn Error + Send + Sync>> {
        let notification_requests = Self::unique_subscriptions_per_device(subscriptions.to_vec())
            .into_iter()
            .flat_map(|subscription| {
                publishable_transactions
                    .iter()
                    .filter(|transaction| transaction.addresses().contains(&subscription.address) && config.should_notify_transaction(transaction, &subscription.address, is_notify_devices, send_addresses))
                    .map(|transaction| {
                        let assets = transaction.asset_ids().iter().filter_map(|id| assets.get(id)).map(|asset_price| asset_price.asset.asset.clone()).collect();
                        (subscription.clone(), (*transaction).clone(), assets)
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let notifications: Vec<Vec<GorushNotification>> = stream::iter(notification_requests)
            .then(|(subscription, transaction, assets)| async move { self.pusher.get_messages(&subscription, transaction, assets).await })
            .try_collect()
            .await?;
        Ok(NotificationsPayload::batches(notifications.into_iter().flatten().collect(), config.notifications_batch_size))
    }

    fn wallet_events(subscriptions: &[DeviceSubscription], subscribed_transactions: &[(&DeviceSubscription, &Transaction)], publishable_transactions: &[&Transaction]) -> Vec<WalletStreamPayload> {
        subscriptions
            .iter()
            .map(|subscription| subscription.wallet_row_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .flat_map(|wallet_id| {
                let wallet_transactions = subscribed_transactions
                    .iter()
                    .filter(|(subscription, _)| subscription.wallet_row_id == wallet_id)
                    .filter(|(_, transaction)| publishable_transactions.iter().any(|candidate| candidate.id == transaction.id))
                    .map(|(_, transaction)| (transaction.id.clone(), *transaction))
                    .collect::<HashMap<_, _>>();
                let transactions = (!wallet_transactions.is_empty()).then(|| WalletStreamPayload {
                    wallet_id,
                    event: WalletStreamEvent::Transactions {
                        transaction_ids: wallet_transactions.keys().cloned().collect(),
                        asset_ids: wallet_transactions.values().flat_map(|transaction| transaction.associated_asset_ids()).collect::<HashSet<_>>().into_iter().collect(),
                    },
                });
                let nfts = wallet_transactions
                    .values()
                    .any(|transaction| transaction.transaction_type == TransactionType::TransferNFT)
                    .then_some(WalletStreamPayload { wallet_id, event: WalletStreamEvent::Nft });
                transactions.into_iter().chain(nfts)
            })
            .collect()
    }

    fn supported_nft_asset_ids(nft_asset_ids: Vec<NFTAssetId>) -> Vec<NFTAssetId> {
        let supported_chains = NFTChain::all().into_iter().map(Chain::from).collect::<HashSet<_>>();
        nft_asset_ids.into_iter().filter(|asset_id| supported_chains.contains(&asset_id.chain)).collect()
    }

    fn should_store_asset_addresses(transaction: &Transaction) -> bool {
        match transaction.state {
            TransactionState::Confirmed | TransactionState::InTransit => true,
            TransactionState::Pending | TransactionState::Failed | TransactionState::Reverted | TransactionState::Refunded => false,
        }
    }

    fn unique_subscriptions_per_device(subscriptions: Vec<DeviceSubscription>) -> Vec<DeviceSubscription> {
        subscriptions
            .into_iter()
            .filter(|sub| sub.device.can_receive_push_notification())
            .fold(HashMap::<(String, String), DeviceSubscription>::new(), |mut best, sub| {
                let key = (sub.device.token.clone(), sub.address.clone());
                best.entry(key)
                    .and_modify(|existing| {
                        if sub.wallet_id.wallet_type().rank() < existing.wallet_id.wallet_type().rank() {
                            *existing = sub.clone();
                        }
                    })
                    .or_insert(sub);
                best
            })
            .into_values()
            .collect()
    }

    fn transactions_for_storage(transactions: Vec<Transaction>, deposit_addresses: &DepositAddressMap, send_addresses: &SendAddressMap, notification_type: &TransactionNotificationType) -> Vec<Transaction> {
        transactions
            .into_iter()
            .filter_map(|mut transaction| {
                if cross_chain::is_from_vault_address(&transaction, send_addresses) {
                    return None;
                }

                if matches!(notification_type, TransactionNotificationType::NewTransaction) && Self::should_mark_in_transit(&transaction, deposit_addresses) {
                    transaction.state = TransactionState::InTransit;
                }

                Some(transaction)
            })
            .collect()
    }

    fn should_mark_in_transit(transaction: &Transaction, deposit_addresses: &DepositAddressMap) -> bool {
        transaction.state == TransactionState::Confirmed
            && CROSS_CHAIN_SOURCE_TYPES.contains(&transaction.transaction_type)
            && !(transaction.transaction_type == TransactionType::Swap && transaction.swap_metadata().is_some())
            && cross_chain::is_cross_chain_swap(transaction, deposit_addresses)
    }

    async fn get_existing_and_missing_assets(&self, assets_ids: Vec<AssetId>, primary_price_max_age: Duration) -> Result<(Vec<primitives::AssetPriceMetadata>, Vec<AssetId>), Box<dyn Error + Send + Sync>> {
        let filters = vec![AssetFilter::Ids(assets_ids.clone().ids())];
        let assets_with_prices = self.repository.get_assets_with_prices(filters, primary_price_max_age).await?;
        let existing_ids = assets_with_prices.iter().map(|asset| asset.asset.asset.id.clone()).collect::<HashSet<_>>();
        let missing_assets = assets_ids.into_iter().filter(|asset_id| !existing_ids.contains(asset_id)).collect();
        Ok((assets_with_prices, missing_assets))
    }

    async fn get_missing_nft_assets(&self, nft_asset_ids: Vec<NFTAssetId>) -> Result<Vec<NFTAssetId>, Box<dyn Error + Send + Sync>> {
        if nft_asset_ids.is_empty() {
            return Ok(Vec::new());
        }
        let identifiers: Vec<String> = nft_asset_ids.iter().map(ToString::to_string).collect();
        let existing_ids: HashSet<NFTAssetId> = self.repository.get_nft_asset_ids(identifiers).await?.into_iter().collect();
        Ok(nft_asset_ids.into_iter().filter(|id| !existing_ids.contains(id)).collect())
    }

    async fn upsert_transactions(&self, transactions: Vec<Transaction>, batch_size: usize, is_notify_devices: bool) -> Result<HashSet<TransactionId>, Box<dyn Error + Send + Sync>> {
        let inserted_transaction_ids = self.repository.set_transactions(transactions.clone(), batch_size).await?;
        for transaction in transactions.iter().filter(|transaction| is_notify_devices && inserted_transaction_ids.contains(&transaction.id)) {
            self.metrics.record_stored(transaction);
            log_stored(transaction);
        }
        Ok(inserted_transaction_ids)
    }
}

fn log_stored(transaction: &Transaction) {
    let chain = transaction.id.chain;
    let hash = transaction.id.hash.as_str();
    let age = DateTime::now() - transaction.created_at;
    info_with_fields!(
        "transaction stored",
        chain = chain.as_ref(),
        hash = hash,
        state = transaction.state.as_ref(),
        transaction_type = transaction.transaction_type.as_ref(),
        age_secs = age.as_secs()
    );
    let Some(metadata) = transaction.perpetual_metadata() else {
        return;
    };
    let decimals = HYPERCORE_PERPETUAL_USDC.decimals;
    info_with_fields!(
        "perpetual stored",
        chain = chain.as_ref(),
        hash = hash,
        transaction_type = transaction.transaction_type.as_ref(),
        market = transaction.asset_id.token_components().and_then(|(_, market, _)| market).unwrap_or_default(),
        direction = metadata.direction.as_ref(),
        size_usd = BigNumberFormatter::value_as_f64(&transaction.value, decimals).unwrap_or_default(),
        pnl_usd = metadata.pnl,
        referral_fee_usd = metadata.referral_fee.and_then(|fee| BigNumberFormatter::value_as_f64(&fee.value, decimals).ok()).unwrap_or_default(),
        is_liquidation = metadata.is_liquidation.unwrap_or_default(),
        age_secs = age.as_secs()
    );
}

fn in_transit_deposit_ids(transactions: &[Transaction], deposit_addresses: &DepositAddressMap) -> BTreeMap<SwapperProvider, Vec<String>> {
    transactions
        .iter()
        .filter(|transaction| transaction.state == TransactionState::InTransit)
        .filter_map(|transaction| Some((cross_chain::swap_provider_with_vault_addresses(transaction, deposit_addresses)?, transaction.id.to_string())))
        .fold(BTreeMap::new(), |mut deposit_ids, (provider, id)| {
            deposit_ids.entry(provider).or_insert_with(Vec::new).push(id);
            deposit_ids
        })
}

fn referral_processing_queue(transaction: &Transaction) -> Option<QueueName> {
    match transaction.transaction_type {
        TransactionType::Swap => transaction.swap_metadata()?.referral_fee.map(|_| QueueName::StoreTransactionsSwaps),
        TransactionType::PerpetualOpenPosition | TransactionType::PerpetualClosePosition => transaction.perpetual_metadata()?.referral_fee.map(|_| QueueName::StoreTransactionsPerpetuals),
        TransactionType::Transfer
        | TransactionType::TransferNFT
        | TransactionType::TokenApproval
        | TransactionType::StakeDelegate
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRewards
        | TransactionType::StakeRedelegate
        | TransactionType::StakeWithdraw
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze
        | TransactionType::AssetActivation
        | TransactionType::SmartContractCall
        | TransactionType::PerpetualModifyPosition
        | TransactionType::EarnDeposit
        | TransactionType::EarnWithdraw => None,
    }
}

fn perpetual_traders(subscribed_transactions: &[(&DeviceSubscription, &Transaction)], is_notify_devices: bool) -> Vec<String> {
    let perpetual_types = TransactionType::perpetual_types();
    subscribed_transactions
        .iter()
        .filter(|(_, transaction)| is_notify_devices && perpetual_types.contains(&transaction.transaction_type))
        .map(|(subscription, _)| subscription.address.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect()
}

fn nft_owners(subscribed_transactions: &[(&DeviceSubscription, &Transaction)]) -> Vec<String> {
    subscribed_transactions
        .iter()
        .filter(|(_, transaction)| transaction.transaction_type == TransactionType::TransferNFT)
        .map(|(subscription, _)| subscription.address.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect()
}

fn should_publish_transaction(notification_type: &TransactionNotificationType, is_inserted: bool) -> bool {
    match notification_type {
        TransactionNotificationType::NewTransaction => is_inserted,
        TransactionNotificationType::StateChange => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_solana::{
        models::{BlockTransaction, SingleTransaction},
        provider::transaction_mapper::{map_single_transaction, map_transaction},
    };
    use num_bigint::BigUint;
    use primitives::{
        Asset, AssetId, DateTime, Device, JsonRpcResult, Price, PriceProvider, SwapProvider, TransactionAssetValue, TransactionPerpetualMetadata, TransactionSwapMetadata, WalletId,
        asset_constants::SOLANA_USDC_ASSET_ID,
        contract_constants::{SOLANA_MAYAN_CPI_PROXY_PROGRAM_ID, SOLANA_RELAY_DEPOSITORY_PROGRAM_ID},
        known_assets::HYPERCORE_PERPETUAL_USDC,
        transaction_metadata_types::TransactionAssetTransfer,
    };

    use crate::ConfigCacher;
    use crate::testkit::{MemoryAssetRepository, MemoryConfigRepository, MemoryNotificationsRepository, MemorySubscriptionRepository, MemoryTransactionsRepository, RecordingStreamProducer, RecordingTransactionStoreMetrics};

    #[tokio::test]
    async fn test_upsert_transactions() {
        let existing = Transaction::mock();
        let new = Transaction::mock_swap();
        let history = Transaction {
            id: TransactionId::new(Chain::Ethereum, "history".to_string()),
            ..Transaction::mock()
        };
        let metrics = Arc::new(RecordingTransactionStoreMetrics::default());
        let consumer = StoreTransactionsConsumer {
            repository: Arc::new(MemoryTransactionsRepository::new(vec![existing.clone()], vec![])),
            cacher: CacherClient::mock(),
            assets: AssetsClient::new(Arc::new(MemoryAssetRepository::new(vec![])), Arc::new(ConfigCacher::new(Arc::new(MemoryConfigRepository::new())))),
            stream_producer: Arc::new(RecordingStreamProducer::new()),
            pusher: Pusher::new(Arc::new(MemoryNotificationsRepository::new(vec![]))),
            config: StoreTransactionsConsumerConfig::mock(),
            vault_client: SwapVaultAddressClient::new(CacherClient::mock()),
            subscription_lookup: Arc::new(SubscriptionLookup::new(Arc::new(MemorySubscriptionRepository::default()))),
            metrics: metrics.clone(),
        };

        let inserted_transaction_ids = consumer.upsert_transactions(vec![existing, new.clone()], 10, true).await.unwrap();
        let inserted_history_ids = consumer.upsert_transactions(vec![history.clone()], 10, false).await.unwrap();

        assert_eq!(inserted_transaction_ids, HashSet::from([new.id.clone()]));
        assert_eq!(inserted_history_ids, HashSet::from([history.id]));
        assert_eq!(metrics.stored(), vec![new]);
    }

    #[test]
    fn test_mayan_swift_deposit_enters_cross_chain_processing() {
        let response: JsonRpcResult<SingleTransaction> = serde_json::from_str(include_str!("../../../gem_solana/testdata/mayan_swift_deposit_token.json")).unwrap();
        let transaction = map_single_transaction(response.result).unwrap();
        let deposit_addresses = DepositAddressMap::from([(SOLANA_MAYAN_CPI_PROXY_PROGRAM_ID.to_string(), SwapProvider::Mayan)]);
        let transactions = StoreTransactionsConsumer::transactions_for_storage(vec![transaction], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.state, TransactionState::InTransit);
        assert_eq!(transaction.asset_id, AssetId::from_token(Chain::Solana, "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB"));
        assert_eq!(transaction.value, BigUint::from(1_000_000_000u64));
        assert_eq!(transaction.asset_ids(), vec![AssetId::from_token(Chain::Solana, "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB")]);
        assert_eq!(cross_chain::swap_provider_with_vault_addresses(transaction, &deposit_addresses), Some(SwapProvider::Mayan));
    }

    #[test]
    fn test_chainflip_solana_vault_swap_enters_cross_chain_processing() {
        let response: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../../gem_solana/testdata/chainflip_vault_swap.json")).unwrap();
        let transaction = map_transaction(&response.result, DateTime::from_timestamp(1_772_283_531), 0).unwrap();
        let mut deposit_addresses = DepositAddressMap::from([("J88B7gmadHzTNGiy54c9Ms8BsEXNdB2fntFyhKpk3qoT".to_string(), SwapProvider::Chainflip)]);
        let transactions = StoreTransactionsConsumer::transactions_for_storage(vec![transaction], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.transaction_type, TransactionType::SmartContractCall);
        assert_eq!(transaction.state, TransactionState::InTransit);
        assert_eq!(cross_chain::swap_provider_with_vault_addresses(transaction, &deposit_addresses), Some(SwapProvider::Chainflip));

        let deposit_ids = in_transit_deposit_ids(&transactions, &deposit_addresses);
        assert_eq!(deposit_ids, BTreeMap::from([(SwapProvider::Chainflip, vec![transaction.id.to_string()])]));

        let stored = Transaction { contract: None, ..transaction.clone() };
        assert_eq!(cross_chain::in_transit_swap_provider(&stored, &deposit_addresses), None);
        deposit_addresses.extend(deposit_ids.into_iter().flat_map(|(provider, ids)| ids.into_iter().map(move |id| (id, provider))));
        assert_eq!(cross_chain::in_transit_swap_provider(&stored, &deposit_addresses), Some(SwapProvider::Chainflip));
    }

    #[test]
    fn test_relay_forward_token_enters_cross_chain_processing() {
        let response: JsonRpcResult<SingleTransaction> = serde_json::from_str(include_str!("../../../gem_solana/testdata/relay_forward_token.json")).unwrap();
        let transaction = map_single_transaction(response.result).unwrap();
        let deposit_addresses = DepositAddressMap::from([("0xf9acf2b30950256def67cea790e16eaaa70a9f91bf4b4d64f33e9a217f8a42f6".to_string(), SwapProvider::Relay)]);
        let transactions = StoreTransactionsConsumer::transactions_for_storage(vec![transaction], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction);

        assert_eq!(transactions.len(), 1);
        assert_eq!(transactions[0].transaction_type, TransactionType::Swap);
        assert_eq!(transactions[0].state, TransactionState::InTransit);
        assert_eq!(in_transit_deposit_ids(&transactions, &deposit_addresses), BTreeMap::from([(SwapProvider::Relay, vec![transactions[0].id.to_string()])]));
    }

    #[test]
    fn test_relay_lookup_table_deposit_enters_cross_chain_processing() {
        let response: JsonRpcResult<SingleTransaction> = serde_json::from_str(include_str!("../../../gem_solana/testdata/relay_deposit_token_lookup_table.json")).unwrap();
        let transaction = map_single_transaction(response.result).unwrap();
        let mut deposit_addresses = DepositAddressMap::from([("0xc6a8c2d31b9e05f9f719c821dff2de43bc811d4efabd39565a355977c7143370".to_string(), SwapProvider::Relay)]);
        let transactions = StoreTransactionsConsumer::transactions_for_storage(vec![transaction], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.state, TransactionState::InTransit);
        assert_eq!(transaction.to, SOLANA_RELAY_DEPOSITORY_PROGRAM_ID);
        assert_eq!(transaction.asset_id, SOLANA_USDC_ASSET_ID.clone());
        assert_eq!(transaction.value, BigUint::from(5_000_000u64));
        assert_eq!(transaction.metadata, None);

        let deposit_ids = in_transit_deposit_ids(&transactions, &deposit_addresses);
        assert_eq!(deposit_ids, BTreeMap::from([(SwapProvider::Relay, vec![transaction.id.to_string()])]));

        let stored = Transaction { data: None, ..transaction.clone() };
        assert_eq!(cross_chain::in_transit_swap_provider(&stored, &deposit_addresses), None);
        deposit_addresses.extend(deposit_ids.into_iter().flat_map(|(provider, ids)| ids.into_iter().map(move |id| (id, provider))));
        assert_eq!(cross_chain::in_transit_swap_provider(&stored, &deposit_addresses), Some(SwapProvider::Relay));
    }

    #[test]
    fn test_subscribed_transactions_asset_filter() {
        let config = StoreTransactionsConsumerConfig::mock();
        let subscriptions = vec![DeviceSubscription::mock("0xfrom")];
        let asset = |asset: Asset, is_enabled: bool| {
            let mut basic = asset.as_basic_primitive();
            basic.properties.is_enabled = is_enabled;
            (basic.asset.id.clone(), AssetPriceMetadata { asset: basic, price: None })
        };
        let assets = HashMap::from([asset(Asset::mock_eth(), true), asset(Asset::mock_ethereum_usdc(), false), asset(HYPERCORE_PERPETUAL_USDC.clone(), false)]);
        let transfer = Transaction::mock();
        let disabled_token_transfer = Transaction::mock_with_params(Asset::mock_ethereum_usdc().id, TransactionType::Transfer, BigUint::from(1u32));
        let perpetual = Transaction::mock_with_params(HYPERCORE_PERPETUAL_USDC.id.clone(), TransactionType::PerpetualOpenPosition, BigUint::from(1u32));
        let missing_asset_transfer = Transaction::mock_with_params(AssetId::from_chain(Chain::Bitcoin), TransactionType::Transfer, BigUint::from(1u32));
        let transactions = vec![transfer, disabled_token_transfer, perpetual, missing_asset_transfer];

        let subscribed = StoreTransactionsConsumer::subscribed_transactions(&config, &subscriptions, &transactions, &assets);

        assert_eq!(
            subscribed.iter().map(|(_, transaction)| transaction.asset_id.clone()).collect::<Vec<_>>(),
            vec![AssetId::from_chain(Chain::Ethereum), HYPERCORE_PERPETUAL_USDC.id.clone()]
        );
    }

    #[test]
    fn test_subscribed_transactions_unsigned_transfers() {
        let config = StoreTransactionsConsumerConfig::mock();
        let subscriptions = ["0xuser", "0xlookalike"].map(DeviceSubscription::mock).to_vec();
        let (token, usdc) = (Asset::mock_erc20(), Asset::mock_ethereum_usdc());
        let assets = HashMap::from([
            (Asset::mock_eth().id, AssetPriceMetadata::mock()),
            (token.id.clone(), AssetPriceMetadata::mock_with_asset(token.clone())),
            (
                usdc.id.clone(),
                AssetPriceMetadata {
                    price: Some(Price::new(1.0, 0.0, DateTime::now(), PriceProvider::Coingecko)),
                    ..AssetPriceMetadata::mock_with_asset(usdc.clone())
                },
            ),
        ]);
        let transfer = |asset: &Asset, from: &str, to: &str, value: u32| TransactionAssetTransfer {
            asset: TransactionAssetValue::new(asset.id.clone(), BigUint::from(value)),
            from: from.to_string(),
            to: to.to_string(),
        };
        let wallets = |sender: &str, asset_transfers: Vec<TransactionAssetTransfer>| {
            let transactions = [Transaction {
                from: sender.to_string(),
                transaction_type: TransactionType::SmartContractCall,
                ..Transaction::mock_with_asset_transfers(asset_transfers)
            }];
            StoreTransactionsConsumer::subscribed_transactions(&config, &subscriptions, &transactions, &assets)
                .into_iter()
                .map(|(subscription, transaction)| (subscription.address.clone(), transaction.finalize(vec![subscription.address.clone()]).transaction_type))
                .collect::<Vec<_>>()
        };
        let row = |address: &str, transaction_type: TransactionType| vec![(address.to_string(), transaction_type)];

        assert_eq!(wallets("0xstranger", vec![transfer(&token, "0xuser", "0xlookalike", 1)]), vec![]);
        assert_eq!(wallets("0xstranger", vec![transfer(&usdc, "0xuser", "0xlookalike", 0)]), vec![]);
        assert_eq!(wallets("0xuser", vec![transfer(&token, "0xuser", "0xfriend", 1)]), row("0xuser", TransactionType::Transfer));
        assert_eq!(wallets("0xbundler", vec![transfer(&usdc, "0xuser", "0xfriend", 1_000_000)]), row("0xuser", TransactionType::Transfer));
        assert_eq!(wallets("0xstranger", vec![transfer(&token, "0xdistributor", "0xuser", 1)]), row("0xuser", TransactionType::Transfer));
        assert_eq!(
            wallets("0xsolver", vec![transfer(&token, "0xuser", "0xpool", 1), transfer(&usdc, "0xpool", "0xuser", 1_000_000)]),
            row("0xuser", TransactionType::Swap)
        );
    }

    #[test]
    fn test_refunded_swap_assets() {
        let usdc = Asset::mock_ethereum_usdc();
        let swap = Transaction::mock_refunded_swap(usdc.id.clone());
        let subscriptions = [DeviceSubscription::mock(&swap.from)];
        let transactions = [swap.clone()];
        let mut assets = HashMap::from([Asset::mock_eth(), Asset::mock_btc()].map(|asset| (asset.id.clone(), AssetPriceMetadata::mock_with_asset(asset))));

        let config = StoreTransactionsConsumerConfig::mock();
        assert!(
            StoreTransactionsConsumer::subscribed_transactions(&config, &subscriptions, &transactions, &assets).is_empty(),
            "a refund in an unknown asset waits like any other unknown asset"
        );

        assets.insert(usdc.id.clone(), AssetPriceMetadata::mock_with_asset(usdc.clone()));
        let subscribed = StoreTransactionsConsumer::subscribed_transactions(&config, &subscriptions, &transactions, &assets);
        assert_eq!(StoreTransactionsConsumer::assets_addresses(&subscribed, &assets), vec![AssetAddress::new(usdc.id, swap.from, None)]);
    }

    #[test]
    fn test_subscribed_transactions_linked_addresses() {
        let config = StoreTransactionsConsumerConfig::mock();
        let subscriptions = vec![DeviceSubscription::mock("0xfrom"), DeviceSubscription::mock("0xto")];
        let assets = HashMap::from([(Asset::mock_eth().id, AssetPriceMetadata::mock())]);
        let transactions = vec![
            Transaction::mock(),
            Transaction::mock_with_params(Asset::mock_eth().id, TransactionType::TokenApproval, BigUint::from(1u32)),
            Transaction::mock_with_params(Asset::mock_eth().id, TransactionType::Swap, BigUint::from(1u32)),
            Transaction {
                state: TransactionState::Reverted,
                ..Transaction::mock_with_params(Asset::mock_eth().id, TransactionType::TransferNFT, BigUint::from(1u32))
            },
        ];

        let subscribed = StoreTransactionsConsumer::subscribed_transactions(&config, &subscriptions, &transactions, &assets);

        assert_eq!(
            subscribed.iter().map(|(subscription, transaction)| (subscription.address.as_str(), transaction.transaction_type.clone())).collect::<Vec<_>>(),
            vec![
                ("0xfrom", TransactionType::Transfer),
                ("0xfrom", TransactionType::TokenApproval),
                ("0xfrom", TransactionType::Swap),
                ("0xfrom", TransactionType::TransferNFT),
                ("0xto", TransactionType::Transfer),
                ("0xto", TransactionType::Swap),
            ]
        );
    }

    #[test]
    fn test_subscribed_transactions_for_storage_skip_swap_payouts() {
        let config = StoreTransactionsConsumerConfig::mock();
        let subscriptions = vec![DeviceSubscription::mock("0xuser")];
        let payout = Transaction::mock_with_asset_transfers(vec![TransactionAssetTransfer {
            asset: TransactionAssetValue::new(AssetId::from_chain(Chain::Ethereum), BigUint::from(1u32)),
            from: "0xvault".to_string(),
            to: "0xuser".to_string(),
        }]);
        let send_addresses = SendAddressMap::from([("0xvault".to_string(), SwapProvider::Mayan)]);

        assert_eq!(StoreTransactionsConsumer::subscribed_transactions_for_storage(&config, vec![payout.clone()], &subscriptions, &SendAddressMap::new()).len(), 1);
        assert_eq!(StoreTransactionsConsumer::subscribed_transactions_for_storage(&config, vec![payout], &subscriptions, &send_addresses).len(), 0);
    }

    #[test]
    fn test_subscribed_transactions_for_storage_keep_subscribed_transfers() {
        let config = StoreTransactionsConsumerConfig {
            max_asset_transfer_count: 15,
            ..StoreTransactionsConsumerConfig::mock()
        };
        let subscriptions = ["0xuser1", "0xuser2", "0xuser3"].map(DeviceSubscription::mock).to_vec();
        let transfer = |index: usize| TransactionAssetTransfer {
            asset: TransactionAssetValue::new(AssetId::from_chain(Chain::Ethereum), BigUint::from(index)),
            from: "0xexchange".to_string(),
            to: format!("0xuser{index}"),
        };
        let batch = Transaction::mock_with_asset_transfers((1..=15).map(transfer).collect());

        let transactions = StoreTransactionsConsumer::subscribed_transactions_for_storage(&config, vec![batch], &subscriptions, &SendAddressMap::new());

        assert_eq!(transactions.len(), 1);
        assert_eq!(transactions[0].assets_addresses().len(), 4);
        assert_eq!(
            subscriptions.iter().map(|subscription| transactions[0].finalize(vec![subscription.address.clone()]).value).collect::<Vec<_>>(),
            [1u32, 2, 3].map(BigUint::from)
        );
    }

    #[test]
    fn test_subscribed_transactions_for_storage_keep_sender_over_limit() {
        let config = StoreTransactionsConsumerConfig::mock();
        let transfer = |index: usize| TransactionAssetTransfer {
            asset: TransactionAssetValue::new(AssetId::from_chain(Chain::Ethereum), BigUint::from(index)),
            from: "0xfrom".to_string(),
            to: format!("0xuser{index}"),
        };
        let batch = Transaction::mock_with_asset_transfers((1..=config.max_asset_transfer_count + 1).map(transfer).collect());

        let sender = StoreTransactionsConsumer::subscribed_transactions_for_storage(&config, vec![batch.clone()], &[DeviceSubscription::mock("0xfrom")], &SendAddressMap::new());
        let recipient = StoreTransactionsConsumer::subscribed_transactions_for_storage(&config, vec![batch], &[DeviceSubscription::mock("0xuser1")], &SendAddressMap::new());

        assert_eq!(sender.len(), 1);
        assert!(recipient.is_empty());
    }

    #[test]
    fn test_supported_nft_asset_ids() {
        let ethereum = NFTAssetId::mock();
        let base = NFTAssetId::new(Chain::Base, "0x1", "1");

        assert_eq!(StoreTransactionsConsumer::supported_nft_asset_ids(vec![ethereum.clone(), base]), vec![ethereum]);
    }

    #[test]
    fn test_should_publish_transaction() {
        assert!(should_publish_transaction(&TransactionNotificationType::NewTransaction, true));
        assert!(!should_publish_transaction(&TransactionNotificationType::NewTransaction, false));
        assert!(should_publish_transaction(&TransactionNotificationType::StateChange, false));
    }

    #[test]
    fn test_referral_processing_queue() {
        let referral_fee = TransactionAssetValue {
            asset_id: AssetId::from_chain(Chain::Ethereum),
            value: BigUint::from(1u32),
        };
        let referral_swap = Transaction {
            metadata: serde_json::to_value(TransactionSwapMetadata::mock().with_referral_fee(Some(referral_fee.clone()))).ok(),
            ..Transaction::mock_swap()
        };
        let referral_perpetual = Transaction {
            transaction_type: TransactionType::PerpetualOpenPosition,
            metadata: serde_json::to_value(TransactionPerpetualMetadata {
                referral_fee: Some(referral_fee),
                ..TransactionPerpetualMetadata::mock()
            })
            .ok(),
            ..Transaction::mock()
        };

        assert_eq!(referral_processing_queue(&referral_swap), Some(QueueName::StoreTransactionsSwaps));
        assert_eq!(referral_processing_queue(&referral_perpetual), Some(QueueName::StoreTransactionsPerpetuals));
        assert_eq!(referral_processing_queue(&Transaction::mock_swap()), None);
        assert_eq!(
            referral_processing_queue(&Transaction {
                transaction_type: TransactionType::PerpetualOpenPosition,
                metadata: serde_json::to_value(TransactionPerpetualMetadata::mock()).ok(),
                ..Transaction::mock()
            }),
            None
        );
        assert_eq!(
            referral_processing_queue(&Transaction {
                transaction_type: TransactionType::Transfer,
                ..referral_swap
            }),
            None
        );
    }

    #[test]
    fn test_transactions_for_storage_state_change_without_swap_metadata() {
        let deposit_addresses = DepositAddressMap::from([("vault".to_string(), SwapProvider::Bridgers)]);
        let transaction = Transaction {
            to: "vault".to_string(),
            transaction_type: TransactionType::Swap,
            metadata: None,
            ..Transaction::mock()
        };

        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![transaction.clone()], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::StateChange),
            vec![transaction]
        );
    }

    #[test]
    fn test_transactions_for_storage() {
        let thorchain_vault = "0xD37BbE5744D730a1d98d8DC97c42F0Ca46aD7146".to_string();
        let near_vault = "TMoD2uJiUAvB2RhLGm1BmzCVVzi5VLFDVt".to_string();
        let relay_depository = SOLANA_RELAY_DEPOSITORY_PROGRAM_ID.to_string();
        let deposit_addresses = DepositAddressMap::from([
            (thorchain_vault.clone(), SwapProvider::Thorchain),
            (near_vault.clone(), SwapProvider::NearIntents),
            (relay_depository.clone(), SwapProvider::Relay),
        ]);
        let send_addresses = SendAddressMap::from([(thorchain_vault.clone(), SwapProvider::Thorchain), (near_vault.clone(), SwapProvider::NearIntents)]);

        let cross_chain = Transaction {
            to: thorchain_vault.clone(),
            memo: Some("=:BTC:bc1qaddress:0/1/0".to_string()),
            ..Transaction::mock()
        };
        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![cross_chain], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
            TransactionState::InTransit
        );

        let vault_no_memo = Transaction {
            to: "bc1qvault".to_string(),
            ..Transaction::mock()
        };
        let deposit_addresses_bc = DepositAddressMap::from([("bc1qvault".to_string(), SwapProvider::Thorchain)]);
        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![vault_no_memo], &deposit_addresses_bc, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
            TransactionState::Confirmed
        );

        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![Transaction::mock()], &DepositAddressMap::new(), &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
            TransactionState::Confirmed
        );

        let swap_type = Transaction {
            transaction_type: TransactionType::Swap,
            memo: Some("=:ETH.USDT:0x858734a6353C9921a78fB3c937c8E20Ba6f36902:1635978e6/1/0".to_string()),
            ..Transaction::mock()
        };
        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![swap_type], &DepositAddressMap::new(), &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
            TransactionState::Confirmed
        );

        let cross_chain_swap_type = Transaction {
            transaction_type: TransactionType::Swap,
            to: near_vault.clone(),
            ..Transaction::mock()
        };
        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![cross_chain_swap_type], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
            TransactionState::InTransit
        );

        let confirmed_cross_chain_swap_update = Transaction {
            transaction_type: TransactionType::Swap,
            to: near_vault.clone(),
            metadata: Some(
                serde_json::to_value(TransactionSwapMetadata::new(
                    AssetId::from_chain(Chain::Solana),
                    BigUint::from(5000000u64),
                    AssetId::from_chain(Chain::Ton),
                    BigUint::from(2508437099u64),
                    SwapProvider::NearIntents,
                ))
                .unwrap(),
            ),
            ..Transaction::mock()
        };
        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![confirmed_cross_chain_swap_update], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
            TransactionState::Confirmed
        );

        let token_approval = Transaction {
            transaction_type: TransactionType::TokenApproval,
            to: "0x337685fdaB40D39bd02028545a4FfA7D287cC3E2".to_string(),
            ..Transaction::mock()
        };
        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![token_approval], &DepositAddressMap::new(), &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
            TransactionState::Confirmed
        );

        for state in [TransactionState::Pending, TransactionState::Failed, TransactionState::Reverted] {
            let unconfirmed_cross_chain_swap = Transaction {
                state,
                transaction_type: TransactionType::Swap,
                to: near_vault.clone(),
                ..Transaction::mock()
            };
            assert_eq!(
                StoreTransactionsConsumer::transactions_for_storage(vec![unconfirmed_cross_chain_swap], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
                state
            );
        }

        let near_intents = Transaction { to: near_vault, ..Transaction::mock() };
        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![near_intents], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
            TransactionState::InTransit
        );

        let relay = Transaction {
            transaction_type: TransactionType::Swap,
            to: relay_depository,
            ..Transaction::mock()
        };
        assert_eq!(
            StoreTransactionsConsumer::transactions_for_storage(vec![relay], &deposit_addresses, &SendAddressMap::new(), &TransactionNotificationType::NewTransaction)[0].state,
            TransactionState::InTransit
        );

        let outbound = Transaction {
            from: thorchain_vault,
            ..Transaction::mock()
        };
        let regular = Transaction::mock();

        let transactions = StoreTransactionsConsumer::transactions_for_storage(vec![outbound, regular.clone()], &DepositAddressMap::new(), &send_addresses, &TransactionNotificationType::NewTransaction);

        assert_eq!(transactions, vec![regular]);
    }

    #[test]
    fn test_should_store_asset_addresses() {
        assert!(StoreTransactionsConsumer::should_store_asset_addresses(&Transaction::mock()));
        assert!(StoreTransactionsConsumer::should_store_asset_addresses(&Transaction {
            state: TransactionState::InTransit,
            ..Transaction::mock()
        }));
        assert!(!StoreTransactionsConsumer::should_store_asset_addresses(&Transaction {
            state: TransactionState::Pending,
            ..Transaction::mock()
        }));
        assert!(!StoreTransactionsConsumer::should_store_asset_addresses(&Transaction {
            state: TransactionState::Failed,
            ..Transaction::mock()
        }));
        assert!(!StoreTransactionsConsumer::should_store_asset_addresses(&Transaction {
            state: TransactionState::Reverted,
            ..Transaction::mock()
        }));
    }

    #[test]
    fn test_unique_subscriptions_per_device() {
        let multicoin = DeviceSubscription::mock("0xABC");
        let single = DeviceSubscription {
            wallet_id: WalletId::Single(Chain::Ethereum, "0xABC".to_string()),
            ..DeviceSubscription::mock("0xABC")
        };
        let view = DeviceSubscription {
            wallet_id: WalletId::View(Chain::Ethereum, "0xABC".to_string()),
            ..DeviceSubscription::mock("0xABC")
        };

        let result = StoreTransactionsConsumer::unique_subscriptions_per_device(vec![view.clone(), single.clone(), multicoin.clone()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].wallet_id, multicoin.wallet_id);

        let result = StoreTransactionsConsumer::unique_subscriptions_per_device(vec![view.clone(), single.clone()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].wallet_id, single.wallet_id);

        let result = StoreTransactionsConsumer::unique_subscriptions_per_device(vec![view.clone()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].wallet_id, view.wallet_id);

        let other_device = DeviceSubscription {
            device: Device {
                id: "device-2".to_string(),
                token: "token-2".to_string(),
                ..Device::mock()
            },
            wallet_id: WalletId::View(Chain::Ethereum, "0xABC".to_string()),
            ..DeviceSubscription::mock("0xABC")
        };
        let result = StoreTransactionsConsumer::unique_subscriptions_per_device(vec![multicoin.clone(), other_device]);
        assert_eq!(result.len(), 2);

        let same_phone = |is_push_enabled| DeviceSubscription {
            device: Device {
                id: "device-2".to_string(),
                is_push_enabled,
                ..Device::mock()
            },
            ..multicoin.clone()
        };
        let result = StoreTransactionsConsumer::unique_subscriptions_per_device(vec![view.clone(), same_phone(true)]);
        assert_eq!(result.len(), 1);

        let result = StoreTransactionsConsumer::unique_subscriptions_per_device(vec![same_phone(false), view.clone()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].wallet_id, view.wallet_id);
    }

    #[test]
    fn test_perpetual_traders() {
        let trader = DeviceSubscription::mock("0xtrader");
        let sender = DeviceSubscription::mock("0xsender");
        let perpetual = Transaction::mock_with_params(HYPERCORE_PERPETUAL_USDC.id.clone(), TransactionType::PerpetualOpenPosition, BigUint::from(1u32));
        let transfer = Transaction::mock();
        let subscribed = [(&trader, &perpetual), (&trader, &perpetual), (&sender, &transfer)];

        assert_eq!(perpetual_traders(&subscribed, true), vec!["0xtrader".to_string()]);
        assert_eq!(perpetual_traders(&subscribed, false), Vec::<String>::new());
    }

    #[test]
    fn test_nft_owners() {
        let owner = DeviceSubscription::mock("0xowner");
        let sender = DeviceSubscription::mock("0xsender");
        let nft = Transaction::mock_with_params(AssetId::from_chain(Chain::Ethereum), TransactionType::TransferNFT, BigUint::from(1u32));
        let transfer = Transaction::mock();

        assert_eq!(nft_owners(&[(&owner, &nft), (&owner, &nft), (&sender, &transfer)]), vec!["0xowner".to_string()]);
    }

    #[test]
    fn test_wallet_events() {
        let native = AssetId::from_chain(Chain::Ethereum);
        let token = AssetId::from_token(Chain::Ethereum, "0xdAC17F958D2ee523a2206206994597C13D831ec7");
        let transaction = Transaction {
            fee_asset_id: native.clone(),
            ..Transaction::mock_with_params(token.clone(), TransactionType::Transfer, BigUint::from(1u32))
        };
        let subscription = DeviceSubscription::mock("0xfrom");

        let events = StoreTransactionsConsumer::wallet_events(std::slice::from_ref(&subscription), &[(&subscription, &transaction)], &[&transaction]);

        let asset_ids = events
            .iter()
            .flat_map(|payload| match &payload.event {
                WalletStreamEvent::Transactions { asset_ids, .. } => asset_ids.clone(),
                _ => vec![],
            })
            .collect::<HashSet<_>>();

        assert_eq!(events.len(), 1);
        assert_eq!(asset_ids, HashSet::from([token, native]));
    }
}
