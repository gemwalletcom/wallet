use super::SwapStatus;
use crate::{Chain, Transaction, TransactionId, TransactionState, TransactionSwapMetadata};
use serde::{Deserialize, Serialize};
use strum::Display;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapResult {
    pub status: SwapStatus,
    pub metadata: Option<TransactionSwapMetadata>,
    pub eta_in_seconds: Option<u32>,
    pub reason: Option<SwapFailureReason>,
    pub payout_transaction_id: Option<TransactionId>,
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

    pub fn with_payout(self, hash: Option<String>) -> Self {
        let destination = self.metadata.as_ref().filter(|_| self.status == SwapStatus::Completed).map(|metadata| metadata.to.asset_id.chain);
        let payout_transaction_id = destination.zip(hash.filter(|hash| !hash.is_empty())).map(|(chain, hash)| TransactionId::new(chain, hash));
        Self { payout_transaction_id, ..self }
    }

    pub fn merged_metadata(self, state: TransactionState, stored: Option<TransactionSwapMetadata>) -> Option<TransactionSwapMetadata> {
        let stored_referral_fee = stored.as_ref().and_then(|metadata| metadata.referral_fee.clone());
        let refund = self.metadata.as_ref().and_then(|metadata| metadata.refund.clone());
        let metadata = match state.swap_status() {
            SwapStatus::Completed => self.metadata.or(stored),
            SwapStatus::AwaitingDeposit | SwapStatus::Pending | SwapStatus::Failed | SwapStatus::Refunded => stored.or(self.metadata),
        }?;
        Some(TransactionSwapMetadata {
            referral_fee: metadata.referral_fee.or(stored_referral_fee).filter(|_| state.swap_status().charges_referral_fee()),
            refund: refund.or(metadata.refund),
            reason: self.reason,
            ..metadata
        })
    }
}

impl From<SwapStatus> for SwapResult {
    fn from(status: SwapStatus) -> Self {
        Self {
            status,
            metadata: None,
            eta_in_seconds: None,
            reason: None,
            payout_transaction_id: None,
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
    use crate::{AssetId, TransactionAssetValue, TransactionUtxoInput};
    use num_bigint::BigUint;

    #[test]
    fn test_merged_metadata() {
        let pair = TransactionSwapMetadata::mock();
        let charged = pair.clone().with_referral_fee(Some(TransactionAssetValue::mock(AssetId::from_chain(Chain::Ethereum))));
        let refunded = pair.clone().with_refund(Some(TransactionAssetValue::mock(AssetId::from_chain(Chain::Ethereum))));
        let merged = |state: TransactionState, metadata: Option<TransactionSwapMetadata>| {
            SwapResult {
                metadata,
                ..SwapResult::from(state.swap_status())
            }
            .merged_metadata(state, Some(charged.clone()))
        };

        assert_eq!(merged(TransactionState::Confirmed, Some(pair.clone())), Some(charged.clone()), "a completed swap keeps the stored fee");
        assert_eq!(merged(TransactionState::Refunded, Some(refunded.clone())), Some(refunded.clone()), "a refund charges no fee");

        let minimum = TransactionSwapMetadata {
            to: TransactionAssetValue::mock(AssetId::from_chain(Chain::Bitcoin)),
            ..refunded.clone()
        };
        for state in [TransactionState::Refunded, TransactionState::Failed] {
            assert_eq!(merged(state, Some(minimum.clone())), Some(refunded.clone()), "a swap that did not go through keeps the quoted pair");
        }
        assert_eq!(merged(TransactionState::Confirmed, Some(minimum.clone())).unwrap().to, minimum.to, "a completed swap takes the paid amount");
        assert_eq!(
            SwapResult {
                metadata: Some(minimum.clone()),
                ..SwapResult::from(SwapStatus::Refunded)
            }
            .merged_metadata(TransactionState::Refunded, None),
            Some(minimum),
            "a refund without a stored pair keeps the provider's"
        );

        assert_eq!(merged(TransactionState::Refunded, None), Some(pair), "a result without a pair keeps the stored one");
    }

    #[test]
    fn test_with_payout() {
        let destination = TransactionSwapMetadata::mock().to.asset_id.chain;
        let payout = |status: SwapStatus, hash: Option<&str>| {
            SwapResult {
                metadata: Some(TransactionSwapMetadata::mock()),
                ..SwapResult::from(status)
            }
            .with_payout(hash.map(str::to_string))
            .payout_transaction_id
        };

        assert_eq!(payout(SwapStatus::Completed, Some("hash")), Some(TransactionId::new(destination, "hash".to_string())));
        assert_eq!(payout(SwapStatus::Completed, Some("")), None);
        assert_eq!(payout(SwapStatus::Completed, None), None);
        for status in [SwapStatus::AwaitingDeposit, SwapStatus::Pending, SwapStatus::Failed, SwapStatus::Refunded] {
            assert_eq!(payout(status, Some("hash")), None, "only a completed swap has paid the user");
        }
    }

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
