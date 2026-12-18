use std::error::Error;
use std::sync::Arc;

use cacher::{CacherClient, ThrottledTask};
use chain_providers::{ChainProviders, TransactionsRequest, TransactionsResult};
use config_keys::ConfigParamKey;
use primitives::Chain;
use streamer::{ChainAddressPayload, StreamProducerQueue, TransactionsPayload, consumer::MessageConsumer};

use crate::ConfigCacher;

pub struct FetchAddressTransactionsConsumerConfig {
    pub request_limit: usize,
}

impl FetchAddressTransactionsConsumerConfig {
    pub async fn read(config: &ConfigCacher, chain: Chain) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            request_limit: config.get_param_usize(&ConfigParamKey::TransactionsRequestLimit(chain)).await?,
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
            TransactionsResult::TransactionRequests(transactions) => self.producer.publish_fetch_transactions(transactions).await,
        }
    }
}
