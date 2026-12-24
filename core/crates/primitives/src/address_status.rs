use serde::{Deserialize, Serialize};
use strum::EnumIter;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, EnumIter)]
#[serde(rename_all = "camelCase")]
pub enum AddressStatus {
    ExternallyControlled,
    SmartAccount7702,
}
