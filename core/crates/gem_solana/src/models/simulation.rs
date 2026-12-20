use std::fmt::{self, Display};

use serde::Deserialize;
use serde_json::Value;

use crate::models::{AccountData, LoadedAddresses, token::TokenBalance};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulateTransactionResult {
    pub err: Option<TransactionError>,
    #[serde(default)]
    pub pre_balances: Vec<u64>,
    #[serde(default)]
    pub post_balances: Vec<u64>,
    pub pre_token_balances: Option<Vec<TokenBalance>>,
    pub post_token_balances: Option<Vec<TokenBalance>>,
    pub units_consumed: Option<u64>,
    pub accounts: Option<Vec<Option<AccountData>>>,
    pub loaded_addresses: Option<LoadedAddresses>,
    pub fee: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(transparent)]
pub struct TransactionError(Value);

impl Display for TransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Value::String(name) => f.write_str(name),
            error => write!(f, "{error}"),
        }
    }
}
