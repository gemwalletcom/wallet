use std::error::Error;
use std::sync::Arc;

use super::repository::Repository;
use chain_providers::ChainProviders;
use primitives::{Transaction, TransactionId, TransactionIdRequest};
use streamer::{FetchTransactionsPayload, StreamProducerQueue, TransactionsPayload, consumer::MessageConsumer};
use swapper::{SwapResultRequest, swapper::GemSwapper};

use crate::transactions::transaction_with_swap_result;

pub struct FetchTransactionConsumer {
    pub providers: ChainProviders,
    pub swapper: Arc<GemSwapper>,
    pub producer: Arc<dyn StreamProducerQueue>,
    pub(crate) repository: Arc<dyn Repository>,
}

impl FetchTransactionConsumer {
    pub(crate) fn new(providers: ChainProviders, swapper: Arc<GemSwapper>, producer: Arc<dyn StreamProducerQueue>, repository: Arc<dyn Repository>) -> Self {
        Self { providers, swapper, producer, repository }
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
        self.producer.publish_transactions(TransactionsPayload::new(chain, transactions)).await
    }
}
