use serde::{Deserialize, Serialize};
use serde_serializers::deserialize_u64_from_str;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chainhead {
    pub last: BlockInfo,
    #[serde(rename = "first")]
    pub first: BlockInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockInfo {
    pub seqno: u64,
    pub root_hash: String,
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub gen_utime: u64,
}
