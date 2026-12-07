use async_trait::async_trait;
use chain_traits::{BlockTransactionsResult, ChainBlockTransactions, ChainTransaction, ChainTransactions, TransactionIdRequest, TransactionsRequest, TransactionsResult};
use std::error::Error;

use gem_client::Client;
use primitives::Transaction;

use crate::{
    TRANSACTIONS_PAGE_LIMIT,
    models::Transaction as AptosTransaction,
    provider::transactions_mapper::{map_block_range_transactions, map_transaction, map_transactions},
    rpc::client::AptosClient,
};

#[async_trait]
impl<C: Client> ChainBlockTransactions for AptosClient<C> {
    async fn get_transactions_by_block(&self, block: u64) -> Result<Vec<Transaction>, Box<dyn Error + Sync + Send>> {
        Ok(map_transactions(self.get_block_transactions(block).await?.transactions))
    }

    async fn get_transactions_in_blocks(&self, blocks: Vec<u64>) -> Vec<BlockTransactionsResult> {
        match self.get_block_range_transactions(&blocks).await {
            Ok(range) => blocks.into_iter().zip(range).map(|(block, transactions)| (block, Ok(map_transactions(transactions)))).collect(),
            Err(error) => {
                let message = error.to_string();
                blocks.into_iter().map(|block| (block, Err(message.clone().into()))).collect()
            }
        }
    }
}

#[async_trait]
impl<C: Client> ChainTransaction for AptosClient<C> {
    async fn get_transaction_by_hash(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn Error + Sync + Send>> {
        let hash = request.hash;
        Ok(map_transaction(self.get_transaction_with_archive(&hash).await?))
    }
}

#[async_trait]
impl<C: Client> ChainTransactions for AptosClient<C> {
    async fn get_transactions_by_address(&self, request: TransactionsRequest) -> Result<TransactionsResult, Box<dyn Error + Sync + Send>> {
        let TransactionsRequest { address, .. } = request;
        Ok(TransactionsResult::Transactions(map_transactions(self.get_transactions_by_address(address).await?)))
    }
}

impl<C: Client> AptosClient<C> {
    pub(crate) async fn get_transaction_with_archive(&self, hash: &str) -> Result<AptosTransaction, Box<dyn Error + Sync + Send>> {
        match (self.get_transaction_by_hash(hash).await, &self.archive) {
            (Ok(transaction), _) => Ok(transaction),
            (Err(_), Some(archive)) => archive.get_transaction_by_hash(hash).await,
            (Err(error), None) => Err(error),
        }
    }

    async fn get_block_range_transactions(&self, blocks: &[u64]) -> Result<Vec<Vec<AptosTransaction>>, Box<dyn Error + Sync + Send>> {
        let (first_block, last_block) = blocks.first().zip(blocks.last()).ok_or("missing Aptos blocks")?;
        let (first, last) = futures::try_join!(self.get_block_header(*first_block), self.get_block_header(*last_block))?;
        let pages = futures::future::try_join_all(
            (first.first_version..=last.last_version)
                .step_by(TRANSACTIONS_PAGE_LIMIT as usize)
                .map(|start| self.get_transactions(start, TRANSACTIONS_PAGE_LIMIT.min(last.last_version + 1 - start))),
        )
        .await?;
        map_block_range_transactions(pages.into_iter().flatten().collect(), last.last_version + 1 - first.first_version, blocks.len() as u64)
    }
}

#[cfg(test)]
mod tests {
    use gem_client::ClientError;
    use gem_client::testkit::MockClient;

    use super::*;

    #[tokio::test]
    async fn test_get_transaction_with_archive() {
        let pruned = MockClient::new().with_get(|_| {
            Err(ClientError::Http {
                status: 404,
                body: br#"{"error_code":"transaction_not_found"}"#.to_vec(),
            })
        });
        let archive = MockClient::new().with_get(|path| {
            assert_eq!(path, "/v1/transactions/by_hash/0xhash");
            Ok(include_str!("../../testdata/transaction_swap_panora_referral_fee.json").as_bytes().to_vec())
        });

        assert!(AptosClient::new(pruned.clone()).get_transaction_with_archive("0xhash").await.is_err());
        assert!(AptosClient::new(pruned).with_archive(archive).get_transaction_with_archive("0xhash").await.is_ok());
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use crate::provider::testkit::{TEST_ADDRESS, TEST_TRANSACTION_ID, create_aptos_test_client};
    use chain_traits::{ChainBlockTransactions, ChainState, ChainTransaction, TransactionIdRequest};

    #[tokio::test]
    async fn test_aptos_get_transactions_by_block() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_aptos_test_client();
        let _latest_block = client.get_block_latest_number().await?;
        let transactions = client.get_transactions_by_block(100000).await?;
        println!("Transactions in block 100000: {}", transactions.len());
        Ok(())
    }

    #[tokio::test]
    async fn test_aptos_get_transactions_in_blocks_matches_single_blocks() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_aptos_test_client();
        let latest_block = client.get_block_latest_number().await?;
        let (first, last) = (latest_block - 120, latest_block - 101);

        let range = client.get_block_range_transactions(&(first..=last).collect::<Vec<_>>()).await?;
        let single = futures::future::try_join_all((first..=last).map(|block| client.get_block_transactions(block))).await?;

        let hashes = |blocks: Vec<Vec<crate::models::Transaction>>| blocks.into_iter().map(|block| block.into_iter().map(|transaction| transaction.hash).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(hashes(range), hashes(single.into_iter().map(|block| block.transactions).collect()));
        Ok(())
    }

    #[tokio::test]
    async fn test_aptos_get_transactions_by_address() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_aptos_test_client();
        let transactions = client.get_transactions_by_address(TEST_ADDRESS.to_string()).await?;
        println!("Address: {}, transactions count: {}", TEST_ADDRESS, transactions.len());
        Ok(())
    }

    #[tokio::test]
    async fn test_aptos_get_transaction_by_hash() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_aptos_test_client();
        let transaction = ChainTransaction::get_transaction_by_hash(&client, TransactionIdRequest::new(primitives::Chain::Aptos, TEST_TRANSACTION_ID.to_string(), None))
            .await?
            .unwrap();

        assert_eq!(transaction.hash(), TEST_TRANSACTION_ID);
        Ok(())
    }
}
