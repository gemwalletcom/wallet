use model_derive::Model;
use serde::{Deserialize, Serialize};

use crate::TransactionFailureReason;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum TransactionStateDetails {
    Pending(TransactionPendingDetails),
    Failed(TransactionFailedDetails),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(rename_all = "camelCase")]
pub struct TransactionPendingDetails {
    pub eta_seconds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Sendable, Hashable")]
#[serde(rename_all = "camelCase")]
pub struct TransactionFailedDetails {
    pub reason: TransactionFailureReason,
}

impl TransactionStateDetails {
    pub fn pending(eta_seconds: u32) -> Self {
        Self::Pending(TransactionPendingDetails { eta_seconds })
    }

    pub fn failed(reason: TransactionFailureReason) -> Self {
        Self::Failed(TransactionFailedDetails { reason })
    }
}
