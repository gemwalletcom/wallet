use core::str;

use date_time::deserialize_datetime_from_millis;
use num_bigint::BigUint;
use primitives::DateTime;
use serde::{Deserialize, Serialize};
use serde_serializers::{deserialize_biguint_from_str, deserialize_option_biguint_from_str, deserialize_u64_from_str};

use crate::constants::{BATCH_ITEM_FAILURE_EVENT, BATCH_ITEM_SUCCESS_EVENT, UTILITY_PALLET};

#[derive(Debug, Clone, Deserialize)]
pub struct BlockHeader {
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub number: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Block {
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub number: u64,
    pub extrinsics: Vec<Extrinsic>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extrinsic {
    pub hash: String,
    pub method: ExtrinsicMethod,
    pub info: ExtrinsicInfo,
    pub success: bool,
    pub args: ExtrinsicArguments,
    pub signature: Option<Signature>,
    #[serde(default)]
    pub events: Vec<ExtrinsicEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtrinsicEvent {
    pub method: ExtrinsicMethod,
}

impl ExtrinsicEvent {
    pub fn batch_item_success(&self) -> Option<bool> {
        match (self.method.pallet.as_str(), self.method.method.as_str()) {
            (UTILITY_PALLET, BATCH_ITEM_SUCCESS_EVENT) => Some(true),
            (UTILITY_PALLET, BATCH_ITEM_FAILURE_EVENT) => Some(false),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtrinsicMethod {
    pub pallet: String,
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtrinsicInfo {
    #[serde(default, deserialize_with = "deserialize_option_biguint_from_str")]
    pub partial_fee: Option<BigUint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExtrinsicArguments {
    Transfer(ExtrinsicTransfer),
    Transfers(ExtrinsicCalls),
    Timestamp(ExtrinsicTimestamp),
    Other(serde_json::Value),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtrinsicTimestamp {
    #[serde(deserialize_with = "deserialize_datetime_from_millis")]
    pub now: DateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtrinsicTransfer {
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub value: BigUint,
    pub dest: AddressId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtrinsicCalls {
    pub calls: Vec<Call>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Call {
    pub method: ExtrinsicMethod,
    pub args: CallArgs,
}

impl Call {
    pub fn transfer(&self) -> (&str, &str, &BigUint) {
        (&self.method.method, &self.args.dest.id, &self.args.value)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallArgs {
    pub dest: AddressId,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub value: BigUint,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddressId {
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Signature {
    pub signer: AddressId,
}
