use std::error::Error;

use serde::de::DeserializeOwned;
use serde_json::Value;

use chain_traits::{ChainPerpetual, ChainProvider, ChainSimulation, ChainStaking, ChainTraits};
use gem_client::Client;
use gem_jsonrpc::client::JsonRpcClient;
use gem_jsonrpc::types::{ERROR_CLIENT_ERROR, JsonRpcError};
use primitives::Chain;

use crate::jsonrpc::XrpRpc;
use crate::models::rpc::{AccountInfoResult, AccountLedger, AccountObjects, FeesResult, LedgerData, LedgerInfo, PathFindRequest, PathFindResult, ServerInfoResult, TransactionBroadcast, ValidatedAccountInfoResult};

pub(crate) const ACCOUNT_NOT_FOUND_ERROR_CODE: i32 = 19;
const TRANSACTION_NOT_FOUND_ERROR_CODE: i32 = 29;

#[derive(Clone, Debug)]
pub struct XrpClient<C: Client + Clone> {
    client: JsonRpcClient<C>,
    pub chain: Chain,
}

impl<C: Client + Clone> XrpClient<C> {
    pub fn new(client: JsonRpcClient<C>) -> Self {
        Self { client, chain: Chain::Xrp }
    }

    pub fn get_chain(&self) -> Chain {
        self.chain
    }

    async fn request<T>(&self, request: XrpRpc) -> Result<T, Box<dyn Error + Send + Sync>>
    where
        T: DeserializeOwned + Send,
    {
        let result: Value = self.client.request(request).await?;
        deserialize_result(result)
    }

    pub async fn get_account_info(&self, address: &str) -> Result<AccountInfoResult, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::GetAccountInfo { address: address.to_string() }).await
    }

    pub async fn get_validated_account_info(&self, address: &str) -> Result<ValidatedAccountInfoResult, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::GetValidatedAccountInfo { address: address.to_string() }).await
    }

    pub async fn get_latest_validated_ledger(&self) -> Result<LedgerInfo, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::GetLatestValidatedLedger).await
    }

    pub async fn get_server_info(&self) -> Result<ServerInfoResult, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::GetServerInfo).await
    }

    pub async fn get_fees(&self) -> Result<FeesResult, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::GetFees).await
    }

    pub async fn broadcast_transaction(&self, data: &str) -> Result<TransactionBroadcast, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::SubmitTransaction { data: data.to_string() }).await
    }

    pub(crate) async fn get_transaction<T>(&self, transaction_id: &str) -> Result<Option<T>, Box<dyn Error + Send + Sync>>
    where
        T: DeserializeOwned + Send,
    {
        match self.request(XrpRpc::GetTransaction { hash: transaction_id.to_string() }).await {
            Ok(transaction) => Ok(Some(transaction)),
            Err(error) if has_error_code(&*error, TRANSACTION_NOT_FOUND_ERROR_CODE) => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub async fn get_account_objects(&self, address: &str) -> Result<AccountObjects, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::GetAccountObjects { address: address.to_string() }).await
    }

    pub async fn get_block_transactions(&self, block_number: u64) -> Result<LedgerData, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::GetLedger { index: block_number }).await
    }

    pub async fn get_account_transactions(&self, address: String, limit: usize) -> Result<AccountLedger, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::GetAccountTransactions { address, limit }).await
    }

    pub async fn get_ledger_account_transactions(&self, address: &str, ledger_index: u64) -> Result<AccountLedger, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::GetLedgerAccountTransactions { address: address.to_string(), ledger_index }).await
    }

    pub async fn find_paths(&self, request: PathFindRequest) -> Result<PathFindResult, Box<dyn Error + Send + Sync>> {
        self.request(XrpRpc::FindPaths(request)).await
    }
}

fn deserialize_result<T>(result: Value) -> Result<T, Box<dyn Error + Send + Sync>>
where
    T: DeserializeOwned,
{
    if let Some(error) = map_error_result(&result) {
        return Err(Box::new(error));
    }

    Ok(serde_json::from_value(result)?)
}

pub(crate) fn default_if_account_not_found<T: Default>(result: Result<T, Box<dyn Error + Send + Sync>>) -> Result<T, Box<dyn Error + Send + Sync>> {
    match result {
        Ok(value) => Ok(value),
        Err(error) if has_error_code(&*error, ACCOUNT_NOT_FOUND_ERROR_CODE) => Ok(T::default()),
        Err(error) => Err(error),
    }
}

fn has_error_code(error: &(dyn Error + Send + Sync + 'static), code: i32) -> bool {
    error.downcast_ref::<JsonRpcError>().is_some_and(|error| error.code == code)
}

fn map_error_result(result: &Value) -> Option<JsonRpcError> {
    if result.get("status").and_then(Value::as_str) != Some("error") {
        return None;
    }

    let code = result.get("error_code").and_then(Value::as_i64).and_then(|value| i32::try_from(value).ok()).unwrap_or(ERROR_CLIENT_ERROR);
    let error = result.get("error").and_then(Value::as_str);
    let error_message = result.get("error_message").and_then(Value::as_str);
    let message = match (error, error_message) {
        (Some(error), Some(error_message)) if error != error_message => format!("{error}: {error_message}"),
        (Some(error), _) => error.to_string(),
        (None, Some(error_message)) => error_message.to_string(),
        (None, None) => "XRP RPC error".to_string(),
    };

    Some(JsonRpcError { code, message })
}

impl<C: Client + Clone> ChainStaking for XrpClient<C> {}

impl<C: Client + Clone> ChainPerpetual for XrpClient<C> {}

impl<C: Client + Clone> chain_traits::ChainAccount for XrpClient<C> {}

impl<C: Client + Clone> ChainSimulation for XrpClient<C> {}

impl<C: Client + Clone> ChainTraits for XrpClient<C> {}

impl<C: Client + Clone> ChainProvider for XrpClient<C> {
    fn get_chain(&self) -> Chain {
        self.chain
    }
}

#[cfg(test)]
mod tests {
    use crate::method;
    use serde_json::json;

    use super::*;

    #[test]
    fn test_deserialize_result() {
        let ledger = deserialize_result::<LedgerInfo>(json!({
            "ledger_index": 80123456,
            "validated": true,
            "ledger": {"close_time": 849571480},
            "status": "success"
        }))
        .unwrap();
        assert_eq!(ledger.ledger_index, 80123456);
        assert!(ledger.validated);

        let error = deserialize_result::<LedgerInfo>(json!({
            "error": "amendmentBlocked",
            "error_code": 14,
            "error_message": "Amendment blocked, need upgrade.",
            "request": {
                "command": method::LEDGER
            },
            "status": "error"
        }))
        .unwrap_err();
        assert_eq!(error.to_string(), "amendmentBlocked: Amendment blocked, need upgrade. (14)");
    }
}
