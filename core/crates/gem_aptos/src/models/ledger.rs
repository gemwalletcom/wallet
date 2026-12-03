use date_time::deserialize_datetime_from_micros;
use primitives::DateTime;
use serde::{Deserialize, Serialize};
use serde_serializers::deserialize_u64_from_str;

use super::transaction::Transaction;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ledger {
    pub chain_id: i32,
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub block_height: u64,
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub epoch: u64,
    #[serde(deserialize_with = "deserialize_datetime_from_micros")]
    pub ledger_timestamp: DateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockHeader {
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub first_version: u64,
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub last_version: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub block_height: String,
    pub transactions: Vec<Transaction>,
}
