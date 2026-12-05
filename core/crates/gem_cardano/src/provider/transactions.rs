use async_trait::async_trait;
use chain_traits::{BlockNotAvailable, ChainBlockTransactions, ChainTransaction, ChainTransactions, TransactionIdRequest, TransactionsRequest, TransactionsResult};
use std::error::Error;

use gem_client::Client;
use primitives::Transaction;

use crate::models::rpc::AddressHistory;
use crate::provider::transactions_mapper::{map_transaction, map_transactions_by_address};
use crate::rpc::client::CardanoClient;

#[async_trait]
impl<C: Client> ChainBlockTransactions for CardanoClient<C> {
    async fn get_transactions_by_block(&self, block_number: u64) -> Result<Vec<Transaction>, Box<dyn Error + Send + Sync>> {
        let block = self.get_block(block_number).await?.blocks.into_iter().next().ok_or(BlockNotAvailable(block_number))?;
        let transactions = block
            .transactions
            .iter()
            .filter_map(|transaction| map_transaction(self.get_chain(), block.forged_at, transaction))
            .collect::<Vec<Transaction>>();
        Ok(transactions)
    }
}

#[async_trait]
impl<C: Client> ChainTransaction for CardanoClient<C> {
    async fn get_transaction_by_hash(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn Error + Sync + Send>> {
        let transaction = self.get_transaction(&request.hash).await?.transactions.into_iter().next();
        Ok(transaction.and_then(|transaction| map_transaction(self.get_chain(), transaction.included_at, &transaction.transaction)))
    }
}

#[async_trait]
impl<C: Client> ChainTransactions for CardanoClient<C> {
    async fn get_transactions_by_address(&self, request: TransactionsRequest) -> Result<TransactionsResult, Box<dyn Error + Sync + Send>> {
        let TransactionsRequest { address, limit, .. } = request;
        let received = self.get_received_transactions(&address, limit).await?.transactions;
        let sent = if received.is_empty() { Vec::new() } else { self.get_sent_transactions(&address, limit).await?.transactions };
        Ok(TransactionsResult::Transactions(map_transactions_by_address(self.get_chain(), AddressHistory { received, sent }, limit)))
    }
}

#[cfg(test)]
mod tests {
    use gem_client::testkit::MockClient;

    use super::*;

    #[tokio::test]
    async fn test_get_transactions_by_address_without_funding() {
        let client = MockClient::new().with_post(|_, body| {
            let request: serde_json::Value = serde_json::from_slice(body).unwrap();
            assert_eq!(request["operationName"], "GetReceivedTransactions");
            Ok(br#"{"data":{"transactions":[]}}"#.to_vec())
        });

        let result = CardanoClient::new(client).get_transactions_by_address(TransactionsRequest::new("unused".to_string(), 1)).await.unwrap();

        assert!(result.transactions().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_get_transactions_by_address() {
        let address = "addr1test";
        let client = MockClient::new().with_post(move |path, body| {
            assert_eq!(path, "/");
            let request: serde_json::Value = serde_json::from_slice(body).unwrap();
            assert_eq!(request["variables"], serde_json::json!({ "address": address, "limit": 25 }));
            let history: serde_json::Value = serde_json::from_str(include_str!("../../testdata/address_transactions.json")).unwrap();
            let transactions = match request["operationName"].as_str().unwrap() {
                "GetReceivedTransactions" => &history["data"]["received"],
                "GetSentTransactions" => &history["data"]["sent"],
                operation => panic!("unexpected operation {operation}"),
            };
            Ok(serde_json::to_vec(&serde_json::json!({"data": {"transactions": transactions}})).unwrap())
        });

        let result = CardanoClient::new(client).get_transactions_by_address(TransactionsRequest::new(address.to_string(), 25)).await.unwrap();

        assert_eq!(
            result.transactions().unwrap().iter().map(|transaction| transaction.hash()).collect::<Vec<_>>(),
            vec!["receive", "send_with_change", "send_max", "old_receive"]
        );
    }
}
