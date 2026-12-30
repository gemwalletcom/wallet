use alloy_primitives::{Address, Bytes, hex};
use gem_client::Client;
use gem_jsonrpc::alien::{self, RpcClient, RpcProvider};
use gem_jsonrpc::client::JsonRpcClient;
use gem_jsonrpc::types::JsonRpcError;

use serde_json::json;
use std::ops::RangeInclusive;
use std::str::FromStr;
use std::sync::Arc;

use super::model::{Block, BlockHeader, Log, TraceCallResult, Transaction, TransactionReceipt};
use crate::jsonrpc::{BlockParameter, EthereumRpc, TransactionObject};
use crate::models::fee::EthereumFeeHistory;
#[cfg(feature = "rpc")]
use crate::multicall3::{
    IMulticall3,
    IMulticall3::{Call3, Result as MulticallResult},
    deployment_by_chain,
};
#[cfg(feature = "rpc")]
use alloy_sol_types::{SolCall, SolEvent};
use primitives::{Chain, EVMChain};

const LOGS_REQUEST_BLOCKS: u64 = 1_000;
const LOGS_REQUEST_LIMIT: u64 = 20;

pub const FUNCTION_ERC20_NAME: &str = "0x06fdde03";
pub const FUNCTION_ERC20_SYMBOL: &str = "0x95d89b41";
pub const FUNCTION_ERC20_DECIMALS: &str = "0x313ce567";

#[derive(Debug, Clone)]
pub struct EthereumClient<C: Client + Clone> {
    pub(crate) chain: EVMChain,
    pub(crate) client: JsonRpcClient<C>,
}

impl<C: Client + Clone> EthereumClient<C> {
    pub fn new(client: JsonRpcClient<C>, chain: EVMChain) -> Self {
        Self { chain, client }
    }

    pub fn for_chain(client: JsonRpcClient<C>, chain: Chain) -> Option<Self> {
        EVMChain::from_chain(chain).map(|evm_chain| Self::new(client, evm_chain))
    }

    pub fn for_provider(provider: Arc<dyn RpcProvider>, chain: Chain) -> Option<EthereumClient<RpcClient>> {
        alien::create_client(provider, chain).ok().and_then(|client| EthereumClient::for_chain(client, chain))
    }

    pub fn get_chain(&self) -> Chain {
        self.chain.to_chain()
    }

    pub async fn eth_call(&self, contract_address: &str, call_data: &[u8]) -> Result<Bytes, Box<dyn std::error::Error + Send + Sync>> {
        let to_address = Address::from_str(contract_address)?;
        Ok(self.client.request(EthereumRpc::call(&to_address.to_string(), call_data.to_vec())).await?)
    }

    pub async fn get_block(&self, block: BlockParameter) -> Result<Option<Block>, JsonRpcError> {
        self.client.request(EthereumRpc::GetBlockByNumber { block, include_transactions: true }).await
    }

    pub async fn get_block_header(&self, block: BlockParameter) -> Result<Option<BlockHeader>, JsonRpcError> {
        self.client.request(EthereumRpc::GetBlockByNumber { block, include_transactions: false }).await
    }

    pub async fn get_block_receipts(&self, block: BlockParameter) -> Result<Option<Vec<TransactionReceipt>>, JsonRpcError> {
        self.client.request(EthereumRpc::GetBlockReceipts { block }).await
    }

    pub async fn get_block_number(&self) -> Result<String, JsonRpcError> {
        self.client.request(EthereumRpc::BlockNumber).await
    }

    pub async fn get_transaction(&self, hash: &str) -> Result<Option<Transaction>, JsonRpcError> {
        self.client.request(EthereumRpc::GetTransactionByHash { hash: hash.to_string() }).await
    }

    pub async fn get_transaction_receipt(&self, hash: &str) -> Result<Option<TransactionReceipt>, JsonRpcError> {
        self.client.request(EthereumRpc::GetTransactionReceipt { hash: hash.to_string() }).await
    }

    pub async fn trace_call(&self, transaction: &TransactionObject) -> Result<TraceCallResult, JsonRpcError> {
        self.client
            .request(EthereumRpc::TraceCall {
                transaction: transaction.clone(),
                block: BlockParameter::Latest,
            })
            .await
    }

    pub async fn get_balance(&self, address: &str) -> Result<String, JsonRpcError> {
        self.client
            .request(EthereumRpc::GetBalance {
                address: address.to_string(),
                block: BlockParameter::Latest,
            })
            .await
    }

    pub async fn get_code(&self, address: &str) -> Result<String, JsonRpcError> {
        self.client
            .request(EthereumRpc::GetCode {
                address: address.to_string(),
                block: BlockParameter::Latest,
            })
            .await
    }

    pub async fn get_gas_price(&self) -> Result<String, JsonRpcError> {
        self.client.request(EthereumRpc::GasPrice).await
    }

    pub async fn get_chain_id(&self) -> Result<String, JsonRpcError> {
        self.client.request(EthereumRpc::ChainId).await
    }

    pub async fn get_transaction_count(&self, address: &str) -> Result<String, JsonRpcError> {
        self.client
            .request(EthereumRpc::GetTransactionCount {
                address: address.to_string(),
                block: BlockParameter::Latest,
            })
            .await
    }

    pub async fn broadcast_transaction(&self, data: &str) -> Result<String, JsonRpcError> {
        self.client.request(EthereumRpc::SendRawTransaction { data: data.to_string() }).await
    }

    pub async fn batch_eth_call<const N: usize>(&self, contract_address: &str, function_selectors: [&str; N]) -> Result<[String; N], Box<dyn std::error::Error + Sync + Send>> {
        let requests: Vec<EthereumRpc> = function_selectors
            .iter()
            .map(|selector| hex::decode(selector).map(|data| EthereumRpc::call(contract_address, data)))
            .collect::<Result<_, _>>()?;
        let results = self.client.requests::<String, _>(requests).await?.take_all()?;
        results.try_into().map_err(|_| "Array conversion failed".into())
    }

    pub async fn get_fee_history(&self, blocks: u64, reward_percentiles: Vec<u64>) -> Result<EthereumFeeHistory, JsonRpcError> {
        self.client.request(EthereumRpc::FeeHistory { blocks, reward_percentiles }).await
    }

    pub async fn estimate_gas(&self, from: Option<&str>, to: &str, value: Option<&str>, data: Option<&str>) -> Result<String, JsonRpcError> {
        let mut params_obj = json!({
            "to": to
        });

        if let Some(from) = from {
            params_obj["from"] = json!(from);
        }

        if let Some(value) = value {
            params_obj["value"] = json!(value);
        }
        if let Some(data) = data {
            params_obj["data"] = json!(data);
        }

        self.client
            .request(EthereumRpc::EstimateGas {
                transaction: params_obj,
                block: BlockParameter::Latest,
            })
            .await
    }

    #[cfg(feature = "rpc")]
    pub async fn multicall3(&self, calls: Vec<Call3>) -> Result<Vec<MulticallResult>, Box<dyn std::error::Error + Sync + Send>> {
        let target = Address::from_str(deployment_by_chain(&self.chain))?;
        self.call_contract(target, IMulticall3::aggregate3Call { calls }).await
    }

    #[cfg(feature = "rpc")]
    pub async fn call_contract<T: SolCall>(&self, target: Address, sol_call: T) -> Result<T::Return, Box<dyn std::error::Error + Sync + Send>> {
        Ok(T::abi_decode_returns(&self.eth_call(&target.to_string(), &sol_call.abi_encode()).await?)?)
    }

    #[cfg(feature = "rpc")]
    pub async fn get_events<E: SolEvent>(&self, contract: &str, blocks: RangeInclusive<u64>) -> Result<Vec<E>, JsonRpcError> {
        let (first, last) = blocks.into_inner();
        let request_blocks = (last.saturating_sub(first) + 1).div_ceil(LOGS_REQUEST_LIMIT).max(LOGS_REQUEST_BLOCKS);
        let requests: Vec<EthereumRpc> = (first..=last)
            .step_by(request_blocks as usize)
            .map(|from_block| EthereumRpc::GetLogs {
                address: contract.to_string(),
                topic: E::SIGNATURE_HASH.to_string(),
                from_block,
                to_block: last.min(from_block + request_blocks - 1),
            })
            .collect();
        let logs = self.client.requests::<Vec<Log>, _>(requests).await?.take_all()?;
        Ok(logs.iter().flatten().filter_map(Log::decode_event).collect())
    }

    #[cfg(feature = "rpc")]
    pub async fn multicall3_map<T, R, const N: usize>(
        &self,
        items: &[T],
        build: impl Fn(&T) -> [Call3; N],
        decode: impl Fn(&[MulticallResult]) -> Result<R, Box<dyn std::error::Error + Send + Sync>>,
    ) -> Result<Vec<R>, Box<dyn std::error::Error + Sync + Send>> {
        let calls = items.iter().flat_map(&build).collect();
        let results = self.multicall3(calls).await?;
        results.chunks(N).map(&decode).collect()
    }
}
