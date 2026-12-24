use super::SwapStatus;
use crate::{Chain, Transaction, TransactionSwapMetadata};
use serde::{Deserialize, Serialize};
use strum::Display;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapResult {
    pub status: SwapStatus,
    pub metadata: Option<TransactionSwapMetadata>,
    pub eta_in_seconds: Option<u32>,
    pub reason: Option<SwapFailureReason>,
}

#[derive(Debug, Clone, PartialEq, Display, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
pub enum SwapFailureReason {
    BelowMinimum,
    ExecutionFailed,
    Expired,
    NoLiquidity,
    Rejected,
    Slippage,
    TradingHalted,
    #[serde(untagged)]
    #[strum(default)]
    Other(String),
}

impl SwapResult {
    pub fn pending() -> Self {
        Self::from(SwapStatus::Pending)
    }

    pub fn awaiting_deposit() -> Self {
        Self::from(SwapStatus::AwaitingDeposit)
    }
}

impl From<SwapStatus> for SwapResult {
    fn from(status: SwapStatus) -> Self {
        Self {
            status,
            metadata: None,
            eta_in_seconds: None,
            reason: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwapResultRequest {
    pub chain: Chain,
    pub transaction_hash: String,
    pub from_address: Option<String>,
    pub deposit_address: Option<String>,
    pub deposit_memo: Option<String>,
}

impl SwapResultRequest {
    pub fn new(chain: Chain, transaction_hash: &str) -> Self {
        Self {
            chain,
            transaction_hash: transaction_hash.to_string(),
            from_address: None,
            deposit_address: None,
            deposit_memo: None,
        }
    }
}

impl From<&Transaction> for SwapResultRequest {
    fn from(transaction: &Transaction) -> Self {
        Self {
            chain: transaction.id.chain,
            transaction_hash: transaction.id.hash.clone(),
            from_address: transaction.sender_address(),
            deposit_address: transaction.recipient_address(),
            deposit_memo: transaction.memo.clone().filter(|memo| !memo.is_empty()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TransactionUtxoInput;
    use num_bigint::BigUint;

    #[test]
    fn test_swap_result_request_from_transaction() {
        let transaction = Transaction {
            to: "deposit".to_string(),
            memo: Some("memo".to_string()),
            ..Transaction::mock()
        };
        let request = SwapResultRequest::from(&transaction);
        assert_eq!(request.chain, transaction.id.chain);
        assert_eq!(request.transaction_hash, transaction.id.hash);
        assert_eq!(request.from_address, Some(transaction.from));
        assert_eq!(request.deposit_address.as_deref(), Some("deposit"));
        assert_eq!(request.deposit_memo.as_deref(), Some("memo"));

        let request = SwapResultRequest::from(&Transaction {
            to: String::new(),
            memo: Some(String::new()),
            ..Transaction::mock()
        });
        assert_eq!(request.deposit_address, None);
        assert_eq!(request.deposit_memo, None);

        let input = |address: &str, value: u32| TransactionUtxoInput {
            address: address.to_string(),
            value: BigUint::from(value),
        };
        let request = SwapResultRequest::from(&Transaction {
            from: String::new(),
            to: String::new(),
            utxo_inputs: Some(vec![input("sender", 166_576)]),
            utxo_outputs: Some(vec![input("sender", 66_432), input("deposit", 100_000)]),
            ..Transaction::mock()
        });
        assert_eq!(request.from_address.as_deref(), Some("sender"));
        assert_eq!(request.deposit_address.as_deref(), Some("deposit"));
    }
}
