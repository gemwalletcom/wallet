use num_bigint::BigUint;
use num_traits::ToPrimitive;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_serializers::deserialize_biguint_from_str;

use crate::gas_budget::calculate_gas_budget;

#[cfg(feature = "rpc")]
use date_time::deserialize_datetime_from_millis;
#[cfg(feature = "rpc")]
use primitives::{DateTime, TransactionFailureReason};

#[cfg(feature = "rpc")]
use super::account::GasObject;
#[cfg(feature = "rpc")]
use super::coin::BalanceChange;

pub const STATUS_SUCCESS: &str = "success";
pub const STATUS_FAILURE: &str = "failure";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiTransaction {
    pub effects: SuiEffects,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiStatus {
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiEffects {
    pub gas_used: GasUsed,
    pub status: SuiStatus,
}

#[derive(Debug, PartialEq)]
pub struct GasEstimate {
    pub fee: u64,
    pub budget: u64,
    pub status: SuiStatus,
}

impl GasEstimate {
    pub fn successful(self) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        if self.status.status != STATUS_SUCCESS {
            return Err(format!("Sui simulation failed: {}", self.status.error.as_deref().unwrap_or("no details available")).into());
        }
        Ok(self)
    }

    pub fn budget_within(&self, gas_room: u64) -> u64 {
        if self.fee <= gas_room { self.budget.min(gas_room) } else { self.budget }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GasUsed {
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub computation_cost: BigUint,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub storage_cost: BigUint,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub storage_rebate: BigUint,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub non_refundable_storage_fee: BigUint,
}

impl GasUsed {
    pub fn calculate_gas_budget(&self) -> Result<u64, Box<dyn std::error::Error + Send + Sync>> {
        match (self.computation_cost.to_u64(), self.storage_cost.to_u64(), self.storage_rebate.to_u64()) {
            (Some(computation), Some(storage), Some(rebate)) => Ok(calculate_gas_budget(computation, storage, rebate)),
            _ => Err("gas cost overflow".into()),
        }
    }
}

pub use TransactionBroadcast as SuiBroadcastTransaction;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionBroadcast {
    pub digest: String,
}

#[cfg(feature = "rpc")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionBlocks {
    pub data: Vec<Digest>,
}

#[cfg(feature = "rpc")]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checkpoint {
    pub epoch: String,
    pub sequence_number: String,
    pub digest: String,
    pub network_total_transactions: String,
    pub previous_digest: String,
    pub timestamp_ms: String,
    pub transactions: Vec<String>,
}

#[cfg(feature = "rpc")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Digest {
    pub digest: String,
    pub sender: Option<String>,
    pub effects: Effect,
    #[serde(default)]
    pub move_call_packages: Vec<String>,
    #[serde(rename = "balanceChanges")]
    pub balance_changes: Option<Vec<BalanceChange>>,
    pub events: Vec<Event>,
    #[serde(rename = "timestampMs", deserialize_with = "deserialize_datetime_from_millis")]
    pub timestamp: DateTime,
}

#[cfg(feature = "rpc")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Effect {
    #[serde(rename = "gasUsed")]
    pub gas_used: GasUsed,
    pub status: Status,
    #[serde(rename = "gasObject")]
    pub gas_object: GasObject,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Status {
    pub status: String,
    #[serde(default)]
    pub failure_reason: Option<TransactionFailureReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(rename = "parsedJson")]
    pub parsed_json: Option<Value>,
    #[serde(rename = "packageId")]
    pub package_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gas_estimate_of_failed_simulation_is_not_a_budget() {
        let estimate = |status: &str| GasEstimate {
            fee: 110_099,
            budget: 132_118,
            status: SuiStatus {
                status: status.to_string(),
                error: Some("InsufficientCoinBalance in command 0".to_string()),
            },
        };

        assert_eq!(estimate(STATUS_SUCCESS).successful().unwrap().budget, 132_118);
        assert_eq!(estimate(STATUS_FAILURE).successful().unwrap_err().to_string(), "Sui simulation failed: InsufficientCoinBalance in command 0");
    }

    #[test]
    fn test_gas_estimate_budget_fits_the_gas_room() {
        let estimate = GasEstimate {
            fee: 1_000_000,
            budget: 1_200_000,
            status: SuiStatus {
                status: STATUS_SUCCESS.to_string(),
                error: None,
            },
        };

        assert_eq!(estimate.budget_within(50_000_000), 1_200_000);
        assert_eq!(estimate.budget_within(1_100_000), 1_100_000);
        assert_eq!(estimate.budget_within(500_000), 1_200_000);
    }
}
