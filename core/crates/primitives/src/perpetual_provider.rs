use model_derive::Model;
use serde::{Deserialize, Serialize};
use std::fmt;
use strum::{AsRefStr, EnumIter, EnumString};

use crate::Chain;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, EnumIter, AsRefStr, EnumString, Model)]
#[model(swift = "Equatable, Hashable, Sendable")]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum PerpetualProvider {
    Hypercore,
}

impl PerpetualProvider {
    pub fn chain(&self) -> Chain {
        match self {
            Self::Hypercore => Chain::HyperCore,
        }
    }
}

impl fmt::Display for PerpetualProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PerpetualProvider::Hypercore => write!(f, "hypercore"),
        }
    }
}
