use super::NearRpcError;
use crate::{
    jsonrpc::NearRpc,
    models::{Account, AccountAccessKey, AccountAccessKeyList, Block, BroadcastResult, Chunk, GasPrice, NodeStatus, ProtocolConfig},
};
use gem_client::Client;
use gem_encoding::encode_base64;
use gem_jsonrpc::{client::JsonRpcClient, types::JsonRpcError};
use primitives::Chain;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::error::Error;

#[derive(Deserialize)]
struct ContractCallResult {
    result: Vec<u8>,
}

#[derive(Debug)]
pub struct NearClient<C: Client + Clone> {
    client: JsonRpcClient<C>,
    pub chain: Chain,
}

impl<C: Client + Clone> NearClient<C> {
    pub fn new(client: JsonRpcClient<C>) -> Self {
        Self { client, chain: Chain::Near }
    }

    pub async fn get_account(&self, address: &str) -> Result<Option<Account>, NearRpcError> {
        match self.client.request_with_error::<_, _, NearRpcError>(NearRpc::GetAccount { account_id: address.to_string() }).await {
            Ok(account) => Ok(Some(account)),
            Err(error) if error.payload.is_unknown_account() => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub async fn call_function<T: Serialize, R: DeserializeOwned>(&self, contract_id: &str, method_name: &str, args: &T) -> Result<R, Box<dyn Error + Sync + Send>> {
        let args = serde_json::to_vec(args)?;
        let response: ContractCallResult = self
            .client
            .request(NearRpc::CallFunction {
                contract_id: contract_id.to_string(),
                method_name: method_name.to_string(),
                args_base64: encode_base64(&args),
            })
            .await?;
        Ok(serde_json::from_slice(&response.result)?)
    }

    pub async fn get_account_access_key(&self, address: &str, public_key: &str) -> Result<AccountAccessKey, JsonRpcError> {
        self.client
            .request(NearRpc::GetAccountAccessKey {
                address: address.to_string(),
                public_key: public_key.to_string(),
            })
            .await
    }

    pub async fn get_account_access_keys(&self, address: &str) -> Result<AccountAccessKeyList, JsonRpcError> {
        self.client.request(NearRpc::GetAccountAccessKeys { address: address.to_string() }).await
    }

    pub async fn get_block(&self, height: u64) -> Result<Block, NearRpcError> {
        self.client.request_with_error(NearRpc::GetBlock { height }).await
    }

    pub async fn get_chunk(&self, chunk_hash: &str) -> Result<Chunk, JsonRpcError> {
        self.client.request(NearRpc::GetChunk { chunk_hash: chunk_hash.to_string() }).await
    }

    pub async fn get_latest_block(&self) -> Result<Block, JsonRpcError> {
        self.client.request(NearRpc::GetLatestBlock).await
    }

    pub async fn get_gas_price(&self) -> Result<GasPrice, JsonRpcError> {
        self.client.request(NearRpc::GetGasPrice).await
    }

    pub async fn get_protocol_config(&self) -> Result<ProtocolConfig, JsonRpcError> {
        self.client.request(NearRpc::GetProtocolConfig).await
    }

    pub async fn get_status(&self) -> Result<NodeStatus, JsonRpcError> {
        self.client.request(NearRpc::GetStatus).await
    }

    pub async fn broadcast_transaction(&self, signed_transaction: &str) -> Result<BroadcastResult, JsonRpcError> {
        self.client
            .request(NearRpc::SendTransaction {
                signed_transaction: signed_transaction.to_string(),
            })
            .await
    }

    pub async fn get_transaction(&self, transaction_hash: &str, sender_account_id: &str) -> Result<BroadcastResult, JsonRpcError> {
        self.client
            .request(NearRpc::GetTransactionStatus {
                transaction_hash: transaction_hash.to_string(),
                sender_account_id: sender_account_id.to_string(),
            })
            .await
    }
}
