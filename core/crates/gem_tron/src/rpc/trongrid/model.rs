use std::collections::HashMap;

use date_time::deserialize_datetime_from_millis;
use primitives::DateTime;
use serde::{Deserialize, Serialize};

use crate::address::serializer::deserialize as tron_address_deserialize;
use crate::models::{TransactionData, TronContractType, TronFrozen, TronUnfrozen};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Data<T> {
    pub data: T,
    #[serde(default)]
    pub meta: Option<Meta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronGridAccount {
    #[serde(default)]
    pub balance: u64,
    #[serde(rename = "frozenV2", default)]
    pub frozen_v2: Vec<TronFrozen>,
    #[serde(rename = "unfrozenV2", default)]
    pub unfrozen_v2: Vec<TronUnfrozen>,
    #[serde(default)]
    pub trc20: Vec<HashMap<String, String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TronGridTransaction {
    #[serde(alias = "txID")]
    pub transaction_id: String,
    pub block_timestamp: u64,
    pub raw_data: Option<TransactionData>,
}

impl TronGridTransaction {
    pub(super) fn is_supported(&self) -> bool {
        self.raw_data
            .as_ref()
            .is_none_or(|data| data.contract.first().and_then(|contract| contract.contract_type).is_some_and(TronContractType::is_transaction_supported))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct TronGridAccountTransaction {
    #[serde(deserialize_with = "deserialize_datetime_from_millis")]
    pub block_timestamp: DateTime,
    pub ret: Vec<TronGridTransactionResult>,
    pub raw_data: TransactionData,
    #[serde(default)]
    pub withdraw_amount: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TronGridTransactionResult {
    #[serde(rename = "contractRet")]
    pub contract_ret: Option<String>,
    #[serde(default)]
    pub fee: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TronGridTokenTransaction {
    #[serde(deserialize_with = "deserialize_datetime_from_millis")]
    pub block_timestamp: DateTime,
    pub token_info: TronGridToken,
    pub from: String,
    pub to: String,
    #[serde(rename = "type")]
    pub event: TronGridTokenEvent,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TronGridToken {
    pub address: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum TronGridTokenEvent {
    Transfer,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TronGridInternalTransaction {
    #[serde(deserialize_with = "deserialize_datetime_from_millis")]
    pub block_timestamp: DateTime,
    #[serde(default, deserialize_with = "tron_address_deserialize")]
    pub from_address: Option<String>,
    #[serde(default, deserialize_with = "tron_address_deserialize")]
    pub to_address: Option<String>,
    pub data: TronGridInternalTransactionData,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TronGridInternalTransactionData {
    pub note: TronGridInternalTransactionKind,
    #[serde(default)]
    pub rejected: bool,
    #[serde(default)]
    pub call_value: TronGridCallValue,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TronGridInternalTransactionKind {
    Call,
    Suicide,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TronGridCallValue {
    #[serde(rename = "_", default)]
    pub coin: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TransactionsQuery {
    pub limit: usize,
    pub fingerprint: Option<String>,
}
