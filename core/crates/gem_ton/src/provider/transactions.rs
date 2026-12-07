use async_trait::async_trait;
use chain_traits::{ChainBlockTransactions, ChainTransaction, ChainTransactions, TransactionIdRequest, TransactionsRequest, TransactionsResult};
use std::error::Error;

use gem_client::Client;
use primitives::Transaction;

use crate::{models::TraceResponse, provider::transactions_mapper::map_trace_transactions, rpc::client::TonClient};

impl<C: Client> TonClient<C> {
    pub async fn get_traces_by_hash(&self, hash: String) -> Result<TraceResponse, Box<dyn Error + Send + Sync>> {
        let traces = self.get_traces_by_message(hash.clone()).await?;
        if traces.traces.is_empty() { self.get_traces_by_transaction(hash).await } else { Ok(traces) }
    }
}

#[async_trait]
impl<C: Client> ChainBlockTransactions for TonClient<C> {
    async fn get_transactions_by_block(&self, block: u64) -> Result<Vec<Transaction>, Box<dyn Error + Sync + Send>> {
        let traces = self.get_traces_by_masterchain_block(block).await?;
        Ok(map_trace_transactions(traces.traces))
    }
}

#[async_trait]
impl<C: Client> ChainTransaction for TonClient<C> {
    async fn get_transaction_by_hash(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn Error + Sync + Send>> {
        let hash = request.hash;
        let traces = self.get_traces_by_hash(hash).await?;
        Ok(map_trace_transactions(traces.traces).into_iter().next())
    }
}

#[async_trait]
impl<C: Client> ChainTransactions for TonClient<C> {
    async fn get_transactions_by_address(&self, request: TransactionsRequest) -> Result<TransactionsResult, Box<dyn Error + Sync + Send>> {
        let TransactionsRequest { address, limit, .. } = request;
        let traces = self.get_traces_by_address(address, limit).await?;
        Ok(TransactionsResult::Transactions(map_trace_transactions(traces.traces)))
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, TEST_TRANSACTION_HEX_HASH, TEST_TRANSACTION_ID, create_ton_test_client};
    use chain_traits::ChainState;

    #[tokio::test]
    async fn test_get_transactions_by_block() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let latest_block = ChainState::get_block_latest_number(&create_ton_test_client()).await?;
        let transactions = ChainBlockTransactions::get_transactions_by_block(&create_ton_test_client(), latest_block).await?;

        println!("Latest block: {}, transactions count: {}", latest_block, transactions.len());

        assert!(!transactions.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_get_transactions_by_address() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let result = ChainTransactions::get_transactions_by_address(&create_ton_test_client(), TransactionsRequest::new(TEST_ADDRESS.to_string(), 10)).await?;
        let transactions = result.transactions().unwrap();
        println!("Address: {}, transactions count: {}", TEST_ADDRESS, transactions.len());

        assert!(!transactions.is_empty());

        Ok(())
    }

    #[tokio::test]
    async fn test_get_transaction_by_hash() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ton_test_client();
        let transaction = ChainTransaction::get_transaction_by_hash(&client, TransactionIdRequest::new(primitives::Chain::Ton, TEST_TRANSACTION_ID.to_string(), None))
            .await?
            .unwrap();

        assert_eq!(transaction.hash(), TEST_TRANSACTION_HEX_HASH);
        Ok(())
    }
}
