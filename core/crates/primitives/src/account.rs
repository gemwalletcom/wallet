use crate::Chain;
use model_derive::Model;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Model)]
#[model(swift = "Equatable, Hashable, Sendable")]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub chain: Chain,
    pub address: String,
    pub derivation_path: String,
    pub extended_public_key: Option<String>,
}

impl Account {
    pub fn public_key(&self) -> Option<&str> {
        self.extended_public_key.as_deref().filter(|key| !key.is_empty())
    }
}
