use async_trait::async_trait;
use chain_traits::{ChainBlockTransactions, ChainTransaction, ChainTransactions, TransactionIdRequest, TransactionsRequest, TransactionsResult};
use futures::{StreamExt, TryStreamExt, stream};
use std::error::Error;

use gem_client::Client;
use primitives::{Transaction, chain_cosmos::CosmosChain};

use super::transactions_mapper::{map_address_transactions, map_transaction_decode, map_transactions};
use crate::rpc::client::CosmosClient;

#[async_trait]
impl<C: Client> ChainBlockTransactions for CosmosClient<C> {
    async fn get_transactions_by_block(&self, block: u64) -> Result<Vec<Transaction>, Box<dyn Error + Sync + Send>> {
        let response = self.get_block(block.to_string().as_str()).await?;
        let transaction_ids = response.block.data.txs.clone().into_iter().filter(|x| x.len() < 1024).flat_map(|x| map_transaction_decode(&x)).collect::<Vec<_>>();

        let receipts = stream::iter(transaction_ids)
            .map(|txid| async move { self.get_transaction(txid.clone()).await?.ok_or_else(|| Box::<dyn Error + Send + Sync>::from(format!("transaction {txid} not indexed"))) })
            .buffer_unordered(5)
            .try_collect()
            .await?;

        Ok(map_transactions(self.chain, receipts))
    }
}

#[async_trait]
impl<C: Client> ChainTransaction for CosmosClient<C> {
    async fn get_transaction_by_hash(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn Error + Sync + Send>> {
        Ok(map_transactions(self.chain, self.get_transaction(request.hash).await?.into_iter().collect()).into_iter().next())
    }
}

#[async_trait]
impl<C: Client> ChainTransactions for CosmosClient<C> {
    async fn get_transactions_by_address(&self, request: TransactionsRequest) -> Result<TransactionsResult, Box<dyn Error + Sync + Send>> {
        let TransactionsRequest { address, limit, .. } = request;
        let key = match self.chain {
            CosmosChain::Cosmos | CosmosChain::Osmosis | CosmosChain::Celestia | CosmosChain::Injective | CosmosChain::Noble => "query",
            CosmosChain::Sei => "events",
            CosmosChain::Thorchain | CosmosChain::Mayachain => return Ok(TransactionsResult::Transactions(vec![])),
        };
        let outbound_query = format!("message.sender='{address}'");
        let inbound_query = format!("transfer.recipient='{address}'");
        let (outbound, inbound) = futures::try_join!(self.get_transactions_by_query(key, &outbound_query, limit), self.get_transactions_by_query(key, &inbound_query, limit))?;
        Ok(TransactionsResult::Transactions(map_transactions(self.chain, map_address_transactions(outbound, inbound))))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use gem_client::testkit::MockClient;

    use super::*;

    #[tokio::test]
    async fn test_get_transactions_by_address() {
        let request_count = Arc::new(AtomicUsize::new(0));
        let request_count_for_client = request_count.clone();
        let client = MockClient::new().with_get(move |path| {
            let address = "celestia1cvh8mpz04az0x7vht6h6ekksg8wd650rq0wm5l";
            let expected_path = match request_count_for_client.fetch_add(1, Ordering::SeqCst) {
                0 => format!("/cosmos/tx/v1beta1/txs?query=message.sender='{address}'&pagination.limit=1&page=1&order_by=ORDER_BY_DESC"),
                1 => format!("/cosmos/tx/v1beta1/txs?query=transfer.recipient='{address}'&pagination.limit=1&page=1&order_by=ORDER_BY_DESC"),
                _ => panic!("unexpected request"),
            };
            assert_eq!(path, expected_path);
            Ok(include_str!("../../testdata/empty_transactions.json").as_bytes().to_vec())
        });

        let result = CosmosClient::new(CosmosChain::Celestia, client)
            .get_transactions_by_address(TransactionsRequest::new("celestia1cvh8mpz04az0x7vht6h6ekksg8wd650rq0wm5l".to_string(), 1))
            .await
            .unwrap();

        assert_eq!(result.transactions().unwrap().len(), 0);
        assert_eq!(request_count.load(Ordering::SeqCst), 2);
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use crate::provider::testkit::{TEST_CELESTIA_ADDRESS, TEST_TRANSACTION_ID, create_celestia_test_client, create_cosmos_test_client};
    use chain_traits::{ChainTransaction, ChainTransactions, TransactionIdRequest, TransactionsRequest};

    #[tokio::test]
    async fn test_celestia_get_transactions_by_address() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let result = create_celestia_test_client().get_transactions_by_address(TransactionsRequest::new(TEST_CELESTIA_ADDRESS.to_string(), 1)).await?;

        assert!(result.transactions().ok_or("expected Celestia transactions")?.len() <= 1);
        Ok(())
    }

    #[tokio::test]
    async fn test_cosmos_get_transaction_by_hash() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_cosmos_test_client();
        let transaction = client.get_transaction_by_hash(TransactionIdRequest::new(primitives::Chain::Cosmos, TEST_TRANSACTION_ID.to_string(), None)).await?.unwrap();

        assert_eq!(transaction.hash(), TEST_TRANSACTION_ID);
        Ok(())
    }
}
