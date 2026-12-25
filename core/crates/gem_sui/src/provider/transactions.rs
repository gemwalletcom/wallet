#[cfg(feature = "rpc")]
use async_trait::async_trait;
#[cfg(feature = "rpc")]
use chain_traits::{BlockNotAvailable, ChainBlockTransactions, ChainTransaction, ChainTransactions, TransactionIdRequest, TransactionsRequest, TransactionsResult};
#[cfg(feature = "rpc")]
use gem_client::Client;
#[cfg(feature = "rpc")]
use gem_jsonrpc::grpc::GrpcStatusError;
use primitives::Transaction;

use crate::models::TransactionBlocks;
use crate::provider::transactions_mapper::{map_transaction, map_transaction_blocks};
use crate::rpc::indexer::mapper::map_graphql_transaction;
use crate::rpc::mapper::{map_checkpoint_transactions, map_transaction_response};
use crate::rpc::{SuiIndexer, SuiProvider};

#[cfg(feature = "rpc")]
#[async_trait]
impl ChainBlockTransactions for SuiProvider {
    async fn get_transactions_by_block(&self, block: u64) -> Result<Vec<Transaction>, Box<dyn std::error::Error + Sync + Send>> {
        let checkpoint = match self.get_checkpoint(block).await {
            Err(error) if GrpcStatusError::is_not_found(&*error) => return Err(BlockNotAvailable(block).into()),
            result => result?,
        };
        let data = map_checkpoint_transactions(checkpoint)?;
        Ok(map_transaction_blocks(TransactionBlocks { data }))
    }
}

#[cfg(feature = "rpc")]
#[async_trait]
impl ChainTransaction for SuiProvider {
    async fn get_transaction_by_hash(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn std::error::Error + Sync + Send>> {
        match self.get_transaction(request.hash.clone()).await.and_then(map_transaction_response) {
            Ok(transaction) => Ok(map_transaction(transaction)),
            Err(_) => self.indexer.get_transaction_by_hash(request).await,
        }
    }
}

#[cfg(feature = "rpc")]
#[async_trait]
impl<C: Client> ChainTransaction for SuiIndexer<C> {
    async fn get_transaction_by_hash(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn std::error::Error + Sync + Send>> {
        Ok(self.get_transaction(&request.hash).await?.map(map_graphql_transaction).and_then(map_transaction))
    }
}

#[cfg(feature = "rpc")]
#[async_trait]
impl<C: Client> ChainTransactions for SuiIndexer<C> {
    async fn get_transactions_by_address(&self, request: TransactionsRequest) -> Result<TransactionsResult, Box<dyn std::error::Error + Sync + Send>> {
        let transactions = self.list_transactions_by_address(&request.address, request.limit).await?;
        Ok(TransactionsResult::Transactions(transactions.into_iter().map(map_graphql_transaction).filter_map(map_transaction).collect()))
    }
}

#[cfg(all(test, feature = "rpc"))]
mod tests {
    use std::error::Error;
    use std::sync::Arc;

    use async_trait::async_trait;
    use chain_traits::{BlockNotAvailable, ChainBlockTransactions};
    use gem_jsonrpc::grpc::{GrpcTransport, validate_grpc_status};

    use crate::rpc::{SuiClient, SuiProvider};

    #[derive(Debug)]
    struct NotFoundTransport;

    #[async_trait]
    impl GrpcTransport for NotFoundTransport {
        async fn unary(&self, _endpoint: &str, _path: &str, _body: Vec<u8>) -> Result<Vec<u8>, Box<dyn Error + Send + Sync>> {
            validate_grpc_status(Some("5"), Some("Checkpoint 359530218 not found")).map(|_| Vec::new())
        }
    }

    #[tokio::test]
    async fn test_get_transactions_by_block_not_found() {
        let provider = SuiProvider::new_rpc_only(SuiClient::new_with_transport("https://example.com", Arc::new(NotFoundTransport)));

        let error = provider.get_transactions_by_block(359530218).await.unwrap_err();

        assert_eq!(error.downcast_ref::<BlockNotAvailable>(), Some(&BlockNotAvailable(359530218)));
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use crate::provider::testkit::*;
    use chain_traits::{ChainBlockTransactions, ChainState, ChainTransaction, ChainTransactionState, ChainTransactions, TransactionIdRequest, TransactionsRequest};
    use primitives::{TransactionState, TransactionStateRequest};

    #[tokio::test]
    async fn test_get_transactions_by_block() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let latest_block = client.get_block_latest_number().await?;
        let transactions = ChainBlockTransactions::get_transactions_by_block(&client, latest_block - 1).await?;

        println!("Transactions in block {}: {}", latest_block - 1, transactions.len());

        Ok(())
    }

    #[tokio::test]
    async fn test_get_transactions_by_address() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let result = client.get_transactions_by_address(TransactionsRequest::new(TEST_ADDRESS.to_string(), 100)).await?;
        let transactions = result.transactions().ok_or("Expected Sui transactions")?;

        assert!(!transactions.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_get_transaction_status() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let latest_block = client.get_block_latest_number().await?;
        let transactions = client.get_transactions_by_block(latest_block - 1).await?;
        let transaction_id = transactions.first().ok_or("No Sui transaction found in latest checkpoint")?.hash().to_string();
        let request = TransactionStateRequest::mock_with_id(transaction_id);
        let status = client.get_transaction_status(request).await?;

        println!("Transaction status: {:?}", status);

        assert!(status.state == TransactionState::Confirmed);
        assert!(status.changes.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_get_transaction_by_hash() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let latest_block = client.get_block_latest_number().await?;
        let mut transaction = None;
        let mut transaction_id = None;
        let mut transaction_block = None;

        for block in (latest_block.saturating_sub(20)..latest_block).rev() {
            let transactions = client.get_transactions_by_block(block).await?;
            for block_transaction in transactions {
                let hash = block_transaction.hash().to_string();
                if let Some(mapped) = ChainTransaction::get_transaction_by_hash(&client, TransactionIdRequest::new(primitives::Chain::Sui, hash.clone(), None)).await? {
                    transaction = Some(mapped);
                    transaction_id = Some(hash);
                    transaction_block = Some(block);
                    break;
                }
            }
            if transaction.is_some() {
                break;
            }
        }
        let transaction = transaction.ok_or("No mappable Sui transaction found in recent checkpoints")?;
        let transaction_id = transaction_id.ok_or("No Sui transaction hash found")?;
        let transaction_block = transaction_block.ok_or("No Sui transaction block found")?;

        println!("Mappable Sui transaction in block {}: {}", transaction_block, transaction_id);

        assert_eq!(transaction.hash(), transaction_id);
        Ok(())
    }
}
