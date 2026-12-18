use std::error::Error;
use std::sync::Arc;

use cacher::{CacherClient, ThrottledTask};
use chain_providers::{ChainProviders, TransactionsRequest, TransactionsResult};
use streamer::{ChainAddressPayload, StreamProducerQueue, TransactionsPayload, consumer::MessageConsumer};

pub struct FetchAddressTransactionsConsumer {
    pub providers: ChainProviders,
    pub producer: Arc<dyn StreamProducerQueue>,
    pub throttle: CacherClient,
    pub request_limit: usize,
}

impl FetchAddressTransactionsConsumer {
    pub fn new(providers: ChainProviders, producer: Arc<dyn StreamProducerQueue>, throttle: CacherClient, request_limit: usize) -> Self {
        Self {
            providers,
            producer,
            throttle,
            request_limit,
        }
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
        let transactions_result = self.providers.get_transactions_by_address_result(chain, TransactionsRequest::new(payload.value.address, self.request_limit)).await?;
        match transactions_result {
            TransactionsResult::Transactions(transactions) => self.producer.publish_transactions(TransactionsPayload::new(chain, transactions)).await,
            TransactionsResult::TransactionRequests(transactions) => self.producer.publish_fetch_transactions(transactions).await,
        }
    }
}
