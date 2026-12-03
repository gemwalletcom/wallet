use crate::transaction_failure_reason::TransactionFailureReason;
use crate::transaction_metadata_types::{TransactionPaymentMetadata, TransactionPerpetualMetadata, TransactionSwapMetadata};
use crate::transaction_state::TransactionState;
use crate::transaction_state_details::TransactionStateDetails;
use num_bigint::BigUint;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransactionUpdate {
    pub state: TransactionState,
    pub changes: Vec<TransactionChange>,
}

impl TransactionUpdate {
    pub fn new(state: TransactionState, changes: Vec<TransactionChange>) -> Self {
        Self { state, changes }
    }

    pub fn new_state(state: TransactionState) -> Self {
        Self { state, changes: Vec::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TransactionChange {
    HashChange { old: String, new: String },
    Metadata(TransactionMetadata),
    BlockNumber(String),
    NetworkFee(BigUint),
    Value(BigUint),
    StateDetails(Option<TransactionStateDetails>),
}

impl TransactionChange {
    pub fn is_state_details(&self) -> bool {
        match self {
            Self::StateDetails(_) => true,
            Self::HashChange { .. } | Self::Metadata(_) | Self::BlockNumber(_) | Self::NetworkFee(_) | Self::Value(_) => false,
        }
    }

    pub fn pending(eta_seconds: u32) -> Self {
        Self::StateDetails(Some(TransactionStateDetails::pending(eta_seconds)))
    }

    pub fn failed(reason: TransactionFailureReason) -> Self {
        Self::StateDetails(Some(TransactionStateDetails::failed(reason)))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TransactionMetadata {
    Perpetual(TransactionPerpetualMetadata),
    Swap(TransactionSwapMetadata),
    Payment(TransactionPaymentMetadata),
}
