use serde::{Deserialize, Serialize};
use serde_serializers::deserialize_u64_from_str;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GasFee {
    pub deprioritized_gas_estimate: u64,
    pub gas_estimate: u64,
    pub prioritized_gas_estimate: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GasSchedule {
    pub entries: Vec<GasScheduleEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GasScheduleEntry {
    pub key: String,
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub val: u64,
}
