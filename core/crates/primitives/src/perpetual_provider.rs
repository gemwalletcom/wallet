use model_derive::Model;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, Display, EnumIter, EnumString};

use crate::Chain;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, EnumIter, AsRefStr, Display, EnumString, Model)]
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
