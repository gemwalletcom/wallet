use serde::Deserialize;
use serde_json::Value;

use super::{TlbAddress, TlbVarUint};

#[derive(Deserialize)]
#[serde(tag = "@type", rename_all = "snake_case")]
pub(crate) enum MessageBody {
    JettonTransfer { amount: TlbVarUint, destination: TlbAddress, forward_payload: TlbCell },
}

#[derive(Deserialize)]
#[serde(tag = "@type", rename_all = "snake_case")]
pub(crate) enum ForwardPayload {
    EmptyCell,
    TextComment {
        text: String,
    },
    #[serde(other)]
    ContractCall,
}

#[derive(Deserialize)]
pub(crate) struct TlbCell {
    value: Value,
}

impl TlbCell {
    pub fn decode(&self) -> Option<ForwardPayload> {
        ForwardPayload::deserialize(self.value.get("cell_reference").unwrap_or(&self.value)).ok()
    }
}
