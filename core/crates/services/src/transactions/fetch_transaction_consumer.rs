use std::error::Error;
use std::sync::Arc;

use super::StoreTransactionsConsumerConfig;
use super::repository::Repository;
use chain_providers::ChainProviders;
use primitives::{Chain, Transaction, TransactionId, TransactionIdRequest};
use streamer::{FetchTransactionsPayload, StreamProducerQueue, TransactionsPayload, consumer::MessageConsumer};
use swapper::{SwapResultRequest, swapper::GemSwapper};

use crate::subscriptions::SubscriptionLookup;
use crate::transactions::transaction_with_swap_result;

pub struct FetchTransactionConsumer {
    pub providers: ChainProviders,
    pub swapper: Arc<GemSwapper>,
    pub producer: Arc<dyn StreamProducerQueue>,
    pub(crate) repository: Arc<dyn Repository>,
    pub(crate) subscription_lookup: Arc<SubscriptionLookup>,
    pub config: StoreTransactionsConsumerConfig,
}

impl FetchTransactionConsumer {
    pub(crate) fn new(
        providers: ChainProviders,
        swapper: Arc<GemSwapper>,
        producer: Arc<dyn StreamProducerQueue>,
        repository: Arc<dyn Repository>,
        subscription_lookup: Arc<SubscriptionLookup>,
        config: StoreTransactionsConsumerConfig,
    ) -> Self {
        Self {
            providers,
            swapper,
            producer,
            repository,
            subscription_lookup,
            config,
        }
    }

    async fn fetch_transaction(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn Error + Send + Sync>> {
        let swap_provider = request.swap_provider;
        let id = TransactionId::new(request.chain, request.hash.clone());
        let transaction = match self.providers.get_transaction_by_hash(request).await? {
            Some(transaction) => transaction,
            None => match self.stored_transaction(id).await? {
                Some(transaction) => transaction,
                None => return Ok(None),
            },
        };
        let Some(provider) = swap_provider else {
            return Ok(Some(transaction));
        };
        let result = self.swapper.get_swap_result(provider, &SwapResultRequest::from(&transaction)).await?;
        Ok(Some(transaction_with_swap_result(transaction, result)))
    }

    async fn stored_transaction(&self, id: TransactionId) -> Result<Option<Transaction>, Box<dyn Error + Send + Sync>> {
        let transactions = self.repository.get_transactions_by_hash(id.hash.clone()).await?;
        Ok(transactions.into_iter().find(|transaction| transaction.id == id))
    }

    async fn transactions_for_storage(&self, chain: Chain, transactions: Vec<Transaction>) -> Result<Vec<Transaction>, Box<dyn Error + Send + Sync>> {
        let senders = transactions
            .iter()
            .filter(|transaction| !self.config.is_transaction_within_asset_transfer_limit(transaction))
            .map(|transaction| transaction.from.clone())
            .collect();
        let subscriptions = self.subscription_lookup.get(chain, senders).await?;
        let subscription_addresses = subscriptions.into_iter().map(|subscription| subscription.address).collect::<Vec<_>>();
        Ok(transactions.into_iter().filter(|transaction| self.config.should_store_transaction(transaction, &subscription_addresses)).collect())
    }
}

impl MessageConsumer<FetchTransactionsPayload, usize> for FetchTransactionConsumer {
    async fn should_consume(&self, _payload: &FetchTransactionsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        Ok(true)
    }

    async fn consume(&self, payload: FetchTransactionsPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let transactions = match payload {
            FetchTransactionsPayload::Transaction(request) => self.fetch_transaction(request).await?.into_iter().collect(),
            FetchTransactionsPayload::Transactions(requests) => self.providers.get_transactions_by_hash(requests).await,
        };
        let Some(chain) = transactions.first().map(|transaction| transaction.id.chain) else {
            return Ok(0);
        };
        let transactions = self.transactions_for_storage(chain, transactions).await?;
        self.producer.publish_transactions(TransactionsPayload::new(chain, transactions)).await
    }
}

#[cfg(test)]
mod tests {
    use gem_reqwest::NativeProvider;
    use num_bigint::BigUint;
    use primitives::{AssetId, DeviceSubscription, TransactionAssetValue, transaction_metadata_types::TransactionAssetTransfer};
    use streamer::QueueName;

    use super::*;
    use crate::testkit::{MemorySubscriptionRepository, MemoryTransactionsRepository, RecordingStreamProducer, StaticChainProvider};

    #[tokio::test]
    async fn test_consume_drops_airdrops_from_strangers() {
        let transfer = TransactionAssetTransfer {
            asset: TransactionAssetValue::new(AssetId::from_token(Chain::Ethereum, "0xtoken"), BigUint::from(1u8)),
            from: "0xfrom".to_string(),
            to: "0xto".to_string(),
        };
        let airdrop = |hash: &str, from: &str| Transaction {
            id: TransactionId::new(Chain::Ethereum, hash.to_string()),
            from: from.to_string(),
            ..Transaction::mock_with_asset_transfers(vec![transfer.clone(); 11])
        };
        let stranger = airdrop("stranger", "0xstranger");
        let subscribed = airdrop("subscribed", "0xsubscribed");
        let ordinary = Transaction {
            id: TransactionId::new(Chain::Ethereum, "ordinary".to_string()),
            ..Transaction::mock()
        };
        let transactions = vec![stranger, subscribed.clone(), ordinary.clone()];
        let subscriptions = Arc::new(MemorySubscriptionRepository::default());
        subscriptions.set_subscriptions(vec![DeviceSubscription::mock("0xsubscribed")]);
        let producer = Arc::new(RecordingStreamProducer::new());
        let consumer = FetchTransactionConsumer::new(
            ChainProviders::mock(StaticChainProvider {
                transactions: transactions.clone(),
                ..StaticChainProvider::mock()
            }),
            Arc::new(GemSwapper::new(Arc::new(NativeProvider::default()))),
            producer.clone(),
            Arc::new(MemoryTransactionsRepository::new(vec![], vec![])),
            Arc::new(SubscriptionLookup::new(subscriptions)),
            StoreTransactionsConsumerConfig::mock(),
        );

        let requests = transactions.into_iter().map(|transaction| TransactionIdRequest::from(transaction.id)).collect();
        let count = consumer.consume(FetchTransactionsPayload::Transactions(requests)).await.unwrap();

        assert_eq!(count, 2);
        assert_eq!(
            producer.published(),
            vec![(QueueName::StoreTransactions, serde_json::to_value(TransactionsPayload::new(Chain::Ethereum, vec![subscribed, ordinary])).unwrap())]
        );
    }
}
