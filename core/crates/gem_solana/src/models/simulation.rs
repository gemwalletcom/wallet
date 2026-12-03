use serde::Deserialize;
use serde_json::Value;

use crate::models::token::TokenBalance;

const INSUFFICIENT_FUNDS_CUSTOM_ERROR: u64 = 1;
const INSUFFICIENT_LAMPORTS_LOG: &str = "Transfer: insufficient lamports ";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulateTransactionResult {
    pub err: Option<Value>,
    #[serde(default)]
    pub pre_balances: Vec<u64>,
    #[serde(default)]
    pub post_balances: Vec<u64>,
    pub pre_token_balances: Option<Vec<TokenBalance>>,
    pub post_token_balances: Option<Vec<TokenBalance>>,
    pub units_consumed: Option<u64>,
    #[serde(default)]
    pub logs: Vec<String>,
}

impl SimulateTransactionResult {
    pub fn is_insufficient_balance(&self) -> bool {
        self.err
            .as_ref()
            .is_some_and(|err| err.get("InsufficientFundsForRent").is_some() || err.pointer("/InstructionError/1/Custom").and_then(Value::as_u64) == Some(INSUFFICIENT_FUNDS_CUSTOM_ERROR))
    }

    pub fn lamports_shortfall(&self) -> Option<u64> {
        self.logs.iter().find_map(|log| {
            let (available, required) = log.strip_prefix(INSUFFICIENT_LAMPORTS_LOG)?.split_once(", need ")?;
            required.parse::<u64>().ok()?.checked_sub(available.parse().ok()?)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn simulation(err: Option<Value>, logs: &[&str]) -> SimulateTransactionResult {
        SimulateTransactionResult {
            err,
            pre_balances: vec![],
            post_balances: vec![],
            pre_token_balances: None,
            post_token_balances: None,
            units_consumed: None,
            logs: logs.iter().map(|log| log.to_string()).collect(),
        }
    }

    #[test]
    fn test_is_insufficient_balance() {
        assert!(simulation(Some(json!({"InstructionError": [2, {"Custom": 1}]})), &[]).is_insufficient_balance());
        assert!(simulation(Some(json!({"InsufficientFundsForRent": {"account_index": 0}})), &[]).is_insufficient_balance());
        assert!(!simulation(Some(json!({"InstructionError": [4, {"Custom": 6010}]})), &[]).is_insufficient_balance());
        assert!(!simulation(Some(json!({"InstructionError": [1, "InvalidArgument"]})), &[]).is_insufficient_balance());
        assert!(!simulation(Some(json!("BlockhashNotFound")), &[]).is_insufficient_balance());
        assert!(!simulation(None, &[]).is_insufficient_balance());
    }

    #[test]
    fn test_lamports_shortfall() {
        let error = Some(json!({"InstructionError": [2, {"Custom": 1}]}));

        assert_eq!(
            simulation(error.clone(), &["Program 11111111111111111111111111111111 invoke [2]", "Transfer: insufficient lamports 1151263, need 1488440"]).lamports_shortfall(),
            Some(337177)
        );
        assert_eq!(simulation(error, &["Program 11111111111111111111111111111111 failed: custom program error: 0x1"]).lamports_shortfall(), None);
    }
}
