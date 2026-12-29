use std::error::Error;
use std::sync::Arc;

use cacher::{CacherClient, ThrottledTask};
use chain_providers::{ChainProviders, TransactionsRequest, TransactionsResult};
use config_keys::{ConfigKey, ConfigParamKey};
use primitives::Chain;
use streamer::{ChainAddressPayload, FetchTransactionsPayload, StreamProducerQueue, TransactionsPayload, consumer::MessageConsumer};

use crate::ConfigCacher;

pub struct FetchAddressTransactionsConsumerConfig {
    pub request_limit: usize,
    pub batch_size: usize,
}

impl FetchAddressTransactionsConsumerConfig {
    pub async fn read(config: &ConfigCacher, chain: Chain) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            request_limit: config.get_param_usize(&ConfigParamKey::TransactionsRequestLimit(chain)).await?,
            batch_size: config.get_usize(ConfigKey::TransactionsStoreBatchSize).await?,
        })
    }
}

pub struct FetchAddressTransactionsConsumer {
    pub providers: ChainProviders,
    pub producer: Arc<dyn StreamProducerQueue>,
    pub throttle: CacherClient,
    pub config: FetchAddressTransactionsConsumerConfig,
}

impl FetchAddressTransactionsConsumer {
    pub fn new(providers: ChainProviders, producer: Arc<dyn StreamProducerQueue>, throttle: CacherClient, config: FetchAddressTransactionsConsumerConfig) -> Self {
        Self { providers, producer, throttle, config }
    }
}

impl MessageConsumer<ChainAddressPayload, usize> for FetchAddressTransactionsConsumer {
    async fn should_consume(&self, payload: &ChainAddressPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.throttle
            .try_start(ThrottledTask::FetchAddressTransactions {
                chain: payload.value.chain.as_ref(),
                address: &payload.value.address,
            })
            .await
    }
    async fn consume(&self, payload: ChainAddressPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let chain = payload.value.chain;
        let transactions_result = self.providers.get_transactions_by_address_result(chain, TransactionsRequest::new(payload.value.address, self.config.request_limit)).await?;
        match transactions_result {
            TransactionsResult::Transactions(transactions) => self.producer.publish_transactions(TransactionsPayload::new(chain, transactions)).await,
            TransactionsResult::TransactionRequests(requests) => {
                for batch in requests.chunks(self.config.batch_size) {
                    self.producer.publish_fetch_transactions(chain, FetchTransactionsPayload::Transactions(batch.to_vec())).await?;
                }
                Ok(requests.len())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use primitives::{ChainAddress, Transaction, TransactionId, TransactionIdRequest};
    use streamer::QueueName;

    use super::*;
    use crate::testkit::{RecordingStreamProducer, StaticChainProvider};

    #[tokio::test]
    async fn test_consume_queues_history_in_batches() {
        let ids = ["a", "b", "c"].map(|hash| TransactionId::new(Chain::Ethereum, hash.to_string()));
        let producer = Arc::new(RecordingStreamProducer::new());
        let consumer = FetchAddressTransactionsConsumer::new(
            ChainProviders::mock(StaticChainProvider {
                transactions: ids.iter().map(|id| Transaction { id: id.clone(), ..Transaction::mock() }).collect(),
                ..StaticChainProvider::mock()
            }),
            producer.clone(),
            CacherClient::mock(),
            FetchAddressTransactionsConsumerConfig { request_limit: 10, batch_size: 2 },
        );

        let count = consumer.consume(ChainAddressPayload::new(ChainAddress::new(Chain::Ethereum, "0x123".to_string()))).await.unwrap();

        let requests = ids.map(TransactionIdRequest::from);
        assert_eq!(count, 3);
        assert_eq!(
            producer.published(),
            requests
                .chunks(2)
                .map(|batch| (QueueName::FetchTransactions, serde_json::to_value(FetchTransactionsPayload::Transactions(batch.to_vec())).unwrap()))
                .collect::<Vec<_>>()
        );
    }
}
