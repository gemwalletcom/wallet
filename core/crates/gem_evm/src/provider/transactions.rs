#[cfg(feature = "rpc")]
use std::collections::HashMap;
use std::error::Error;

#[cfg(feature = "rpc")]
use async_trait::async_trait;
#[cfg(feature = "rpc")]
use chain_traits::{BlockNotAvailable, BlockTransactionsResult, ChainBlockTransactions, ChainTransaction, TransactionIdRequest, collect_block_transactions};
use gem_client::Client;
use gem_jsonrpc::types::JsonRpcError;
use num_bigint::BigUint;
use primitives::Transaction;
use serde::de::DeserializeOwned;

use crate::jsonrpc::{BlockParameter, EthereumRpc};
use crate::rpc::{
    EthereumMapper, EthereumProvider,
    model::{Block, TransactionReceipt},
};

#[cfg(feature = "rpc")]
#[async_trait]
impl<C: Client + Clone> ChainBlockTransactions for EthereumProvider<C> {
    async fn get_transactions_by_block(&self, block: u64) -> Result<Vec<Transaction>, Box<dyn Error + Sync + Send>> {
        collect_block_transactions(self.get_transactions_in_blocks(vec![block]).await)
    }

    async fn get_transactions_in_blocks(&self, blocks: Vec<u64>) -> Vec<BlockTransactionsResult> {
        self.get_transactions_in_blocks_with_receipts(blocks)
            .await
            .into_iter()
            .map(|(block, result)| (block, result.map(|transactions| transactions.into_iter().map(|(transaction, _)| transaction).collect())))
            .collect()
    }
}

#[cfg(feature = "rpc")]
impl<C: Client + Clone> EthereumProvider<C> {
    pub async fn get_transactions_in_blocks_with_receipts(&self, numbers: Vec<u64>) -> Vec<BlockTransactionsResult<(Transaction, TransactionReceipt)>> {
        let blocks = self.request_blocks::<Block>(&numbers, |block| EthereumRpc::GetBlockByNumber { block, include_transactions: true }).await;
        let with_transactions = numbers
            .iter()
            .zip(&blocks)
            .filter(|(_, block)| block.as_ref().is_ok_and(|block| !block.transactions.is_empty()))
            .map(|(number, _)| *number)
            .collect::<Vec<_>>();
        let receipts = self.request_blocks(&with_transactions, |block| EthereumRpc::GetBlockReceipts { block }).await;
        let mut receipts = with_transactions.into_iter().zip(receipts).collect::<HashMap<_, _>>();

        numbers
            .into_iter()
            .zip(blocks)
            .map(|(number, block)| {
                let transactions = block.and_then(|block| match receipts.remove(&number) {
                    Some(receipts) => Ok(self.map_block_transactions(block, receipts?)),
                    None => Ok(Vec::new()),
                });
                (number, transactions)
            })
            .collect()
    }

    async fn request_blocks<T: DeserializeOwned + Send>(&self, numbers: &[u64], request: impl Fn(BlockParameter) -> EthereumRpc) -> Vec<Result<T, Box<dyn Error + Sync + Send>>> {
        let requests = numbers.iter().map(|&number| request(BlockParameter::Number(number))).collect();
        let results = self.client.request_each::<Option<T>, _>(requests).await;
        numbers.iter().zip(results).map(|(&number, result)| Ok(result?.ok_or(BlockNotAvailable(number))?)).collect()
    }

    fn map_block_transactions(&self, block: Block, receipts: Vec<TransactionReceipt>) -> Vec<(Transaction, TransactionReceipt)> {
        block
            .transactions
            .into_iter()
            .zip(receipts)
            .filter_map(|(transaction, receipt)| EthereumMapper::map_transaction_with_parser(self.get_chain(), &transaction, &receipt, &block.timestamp, self.provider.protocol_parser()).map(|transaction| (transaction, receipt)))
            .collect()
    }

    pub async fn get_transaction_with_receipt(&self, request: TransactionIdRequest) -> Result<Option<(Transaction, TransactionReceipt)>, Box<dyn Error + Sync + Send>> {
        let TransactionIdRequest { hash, block_number, .. } = request;
        let (transaction, receipt, timestamp) = futures::try_join!(self.get_transaction(&hash), self.get_transaction_receipt(&hash), self.known_block_timestamp(block_number),)?;
        let (Some(transaction), Some(receipt)) = (transaction, receipt) else {
            return Ok(None);
        };
        let timestamp = match timestamp {
            Some(timestamp) => Some(timestamp),
            None => self.known_block_timestamp(Some(receipt.block_number)).await?,
        };
        let Some(timestamp) = timestamp else {
            return Ok(None);
        };
        Ok(EthereumMapper::map_transaction_with_parser(self.get_chain(), &transaction, &receipt, &timestamp, self.provider.protocol_parser()).map(|transaction| (transaction, receipt)))
    }

    async fn known_block_timestamp(&self, block_number: Option<u64>) -> Result<Option<BigUint>, JsonRpcError> {
        match block_number {
            Some(block_number) => Ok(self.get_block_header(BlockParameter::Number(block_number)).await?.map(|header| header.timestamp)),
            None => Ok(None),
        }
    }
}

#[cfg(feature = "rpc")]
#[async_trait]
impl<C: Client + Clone> ChainTransaction for EthereumProvider<C> {
    async fn get_transaction_by_hash(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn Error + Sync + Send>> {
        Ok(self.get_transaction_with_receipt(request).await?.map(|(transaction, _)| transaction))
    }
}

#[cfg(all(test, feature = "rpc"))]
mod tests {
    use std::sync::{Arc, Mutex};

    use chain_traits::{BlockNotAvailable, ChainBlockTransactions, ChainTransaction, TransactionIdRequest};
    use gem_client::{ClientError, testkit::MockClient};
    use gem_jsonrpc::{JsonRpcClient, testkit::mock_jsonrpc_client};
    use primitives::{Chain, EVMChain, testkit::json::load_json_rpc_result};
    use serde_json::{Value, json};

    use crate::{
        method,
        rpc::{EthereumClient, EthereumProvider},
    };

    #[tokio::test]
    async fn test_get_transactions_by_block_null() {
        let client = mock_jsonrpc_client(|_, _| Ok(Value::Null));
        let provider = EthereumProvider::new_rpc_only(EthereumClient::new(client, EVMChain::Ink));

        let error = provider.get_transactions_by_block(54181824).await.unwrap_err();

        assert_eq!(error.downcast_ref::<BlockNotAvailable>(), Some(&BlockNotAvailable(54181824)));
        assert_eq!(error.to_string(), "block 54181824 not available");
    }

    #[tokio::test]
    async fn test_get_transactions_by_block_receipts_null() {
        let client = mock_jsonrpc_client(|method, _| match method {
            method::ETH_GET_BLOCK_BY_NUMBER => Ok(json!({
                "timestamp": "0x65a1f600",
                "transactions": [load_json_rpc_result::<Value>(include_str!("../../testdata/transfer_erc20.json"))]
            })),
            method::ETH_GET_BLOCK_RECEIPTS => Ok(Value::Null),
            other => panic!("unexpected method {other}"),
        });
        let provider = EthereumProvider::new_rpc_only(EthereumClient::new(client, EVMChain::Ethereum));

        let error = provider.get_transactions_by_block(26514812).await.unwrap_err();

        assert_eq!(error.downcast_ref::<BlockNotAvailable>(), Some(&BlockNotAvailable(26514812)));
    }

    #[tokio::test]
    async fn test_get_transactions_in_blocks() {
        let batches = Arc::new(Mutex::new(Vec::new()));
        let sent = batches.clone();
        let client = MockClient::new().with_post(move |_, body| {
            let requests = serde_json::from_slice::<Vec<Value>>(body).unwrap();
            let calls = requests.iter().map(|request| (request["method"].as_str().unwrap(), request["params"][0].as_str().unwrap())).collect::<Vec<_>>();
            sent.lock().unwrap().push(calls.iter().map(|(method, block)| format!("{method} {block}")).collect::<Vec<_>>());
            let results = calls.into_iter().map(|call| match call {
                (method::ETH_GET_BLOCK_BY_NUMBER, "0x1" | "0x4") => json!({
                    "timestamp": "0x65a1f600",
                    "transactions": [load_json_rpc_result::<Value>(include_str!("../../testdata/transfer_erc20.json"))]
                }),
                (method::ETH_GET_BLOCK_BY_NUMBER, "0x2") => json!({ "timestamp": "0x65a1f600", "transactions": [] }),
                (method::ETH_GET_BLOCK_BY_NUMBER, "0x3") | (method::ETH_GET_BLOCK_RECEIPTS, "0x4") => Value::Null,
                (method::ETH_GET_BLOCK_RECEIPTS, "0x1") => json!([load_json_rpc_result::<Value>(include_str!("../../testdata/transfer_erc20_receipt.json"))]),
                other => panic!("unexpected call {other:?}"),
            });
            Ok(serde_json::to_vec(&requests.iter().zip(results).map(|(request, result)| json!({ "id": request["id"], "result": result })).collect::<Vec<_>>()).unwrap())
        });
        let provider = EthereumProvider::new_rpc_only(EthereumClient::new(JsonRpcClient::new(client), EVMChain::Ethereum));

        let results = provider.get_transactions_in_blocks(vec![1, 2, 3, 4]).await.into_iter();
        let results = results.map(|(block, result)| (block, result.map(|transactions| transactions.len()).map_err(|error| error.downcast_ref::<BlockNotAvailable>().copied())));

        assert_eq!(results.collect::<Vec<_>>(), vec![(1, Ok(1)), (2, Ok(0)), (3, Err(Some(BlockNotAvailable(3)))), (4, Err(Some(BlockNotAvailable(4))))]);
        assert_eq!(
            *batches.lock().unwrap(),
            vec![
                vec!["eth_getBlockByNumber 0x1", "eth_getBlockByNumber 0x2", "eth_getBlockByNumber 0x3", "eth_getBlockByNumber 0x4"],
                vec!["eth_getBlockReceipts 0x1", "eth_getBlockReceipts 0x4"],
            ]
        );
    }

    #[tokio::test]
    async fn test_get_transaction_by_hash_with_known_block() {
        let transport = MockClient::new().with_post(|_, body| {
            let request: Value = serde_json::from_slice(body).map_err(|error| ClientError::Serialization(error.to_string()))?;
            let result = match request["method"].as_str().unwrap() {
                method::ETH_GET_TRANSACTION_BY_HASH => load_json_rpc_result(include_str!("../../testdata/transfer_erc20.json")),
                method::ETH_GET_TRANSACTION_RECEIPT => load_json_rpc_result(include_str!("../../testdata/transfer_erc20_receipt.json")),
                method::ETH_GET_BLOCK_BY_NUMBER => {
                    assert_eq!(request["params"], json!(["0x150db7d1", false]));
                    json!({ "number": "0x150db7d1", "timestamp": "0x65a1f600" })
                }
                other => panic!("unexpected method {other}"),
            };
            serde_json::to_vec(&json!({ "jsonrpc": "2.0", "id": request["id"], "result": result })).map_err(|error| ClientError::Serialization(error.to_string()))
        });
        let client = EthereumProvider::new_rpc_only(EthereumClient::new(JsonRpcClient::new(transport), EVMChain::Arbitrum));

        let transaction = client
            .get_transaction_by_hash(TransactionIdRequest::new(Chain::Arbitrum, "0xd6878ac03656ac15c9bc24cc4daf3ff276de637ec2d9708c420186f6cba9dc06".to_string(), Some(0x150db7d1)))
            .await
            .unwrap()
            .unwrap();

        assert_eq!(transaction.hash(), "0xd6878ac03656ac15c9bc24cc4daf3ff276de637ec2d9708c420186f6cba9dc06");
    }

    #[tokio::test]
    async fn test_get_transaction_by_hash_block_not_available() {
        let client = mock_jsonrpc_client(|method, _| match method {
            method::ETH_GET_TRANSACTION_BY_HASH => Ok(load_json_rpc_result(include_str!("../../testdata/transfer_erc20.json"))),
            method::ETH_GET_TRANSACTION_RECEIPT => Ok(load_json_rpc_result(include_str!("../../testdata/transfer_erc20_receipt.json"))),
            method::ETH_GET_BLOCK_BY_NUMBER => Ok(Value::Null),
            other => panic!("unexpected method {other}"),
        });
        let provider = EthereumProvider::new_rpc_only(EthereumClient::new(client, EVMChain::Base));

        let transaction = provider
            .get_transaction_by_hash(TransactionIdRequest::new(Chain::Base, "0xd6878ac03656ac15c9bc24cc4daf3ff276de637ec2d9708c420186f6cba9dc06".to_string(), None))
            .await
            .unwrap();

        assert_eq!(transaction, None);
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use crate::provider::testkit::{TEST_ADDRESS, TEST_TRANSACTION_ID, create_ethereum_test_asset_balance_provider, create_ethereum_test_client, create_ethereum_test_transactions_by_address_provider, create_smartchain_test_client};
    use chain_traits::{ChainBlockTransactions, ChainState, ChainTransaction, ChainTransactionBroadcast, ChainTransactions, TransactionIdRequest, TransactionsRequest, collect_block_transactions};
    use num_bigint::BigUint;
    use primitives::{BroadcastOptions, Chain};
    use std::error::Error;

    use crate::rpc::AssetBalanceProvider;

    #[tokio::test]
    async fn test_ethereum_get_transactions_by_address() -> Result<(), Box<dyn Error + Send + Sync>> {
        let transactions_by_address = create_ethereum_test_transactions_by_address_provider();
        let result = ChainTransactions::get_transactions_by_address(&transactions_by_address, TransactionsRequest::new(TEST_ADDRESS.to_string(), 5)).await?;
        let transaction_requests = result.transaction_requests().unwrap();
        assert!(!transaction_requests.is_empty());
        assert!(transaction_requests.iter().all(|transaction| transaction.chain == Chain::Ethereum));

        Ok(())
    }

    #[tokio::test]
    async fn test_smartchain_get_transactions_in_blocks_matches_single_blocks() -> Result<(), Box<dyn Error + Send + Sync>> {
        let client = create_smartchain_test_client();
        let latest_block = client.get_block_latest_number().await?;
        let blocks = (latest_block - 12..latest_block - 9).collect::<Vec<_>>();

        let batch = collect_block_transactions(client.get_transactions_in_blocks(blocks.clone()).await)?;
        let single = futures::future::try_join_all(blocks.into_iter().map(|block| client.get_transactions_by_block(block))).await?.concat();

        assert_eq!(batch, single);
        Ok(())
    }

    #[tokio::test]
    async fn test_ethereum_get_assets_balances() -> Result<(), Box<dyn Error + Send + Sync>> {
        let asset_balances = create_ethereum_test_asset_balance_provider();
        let balances = AssetBalanceProvider::get_asset_balances(&asset_balances, TEST_ADDRESS.to_string()).await?;

        println!("Balances: {:#?}", balances);

        assert!(!balances.is_empty());

        let has_assets = balances.iter().any(|balance| balance.asset_id.token_id.is_some() && balance.balance.available > BigUint::from(0u32));
        assert!(has_assets);

        Ok(())
    }

    #[tokio::test]
    async fn test_ethereum_transaction_broadcast_invalid_data() -> Result<(), Box<dyn Error + Send + Sync>> {
        let client = create_ethereum_test_client();
        let invalid_tx = "0xinvalidtransactiondata";
        let options = BroadcastOptions::default();

        let result = client.transaction_broadcast(invalid_tx.to_string(), options).await;

        assert!(result.is_err());

        Ok(())
    }

    #[tokio::test]
    async fn test_ethereum_get_transaction_by_hash() -> Result<(), Box<dyn Error + Send + Sync>> {
        let client = create_ethereum_test_client();
        let transaction = ChainTransaction::get_transaction_by_hash(&client, TransactionIdRequest::new(client.get_chain(), TEST_TRANSACTION_ID.to_string(), None))
            .await?
            .unwrap();

        assert_eq!(transaction.hash(), TEST_TRANSACTION_ID);
        Ok(())
    }
}
