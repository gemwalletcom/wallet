use serde::{Deserialize, Serialize};
use serde_serializers::deserialize_u64_from_str;

use super::coin::CoinData;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub sequence_number: u64,
    pub authentication_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resource<T> {
    #[serde(rename = "type")]
    pub type_field: String,
    pub data: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceData {
    pub coin: Option<CoinData>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Features {
    pub features: String,
}
