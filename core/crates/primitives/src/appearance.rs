use model_derive::Model;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumString};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, AsRefStr, EnumString, PartialEq, Eq, Hash, Model)]
#[model(swift = "Equatable, Hashable, Sendable, CaseIterable")]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Appearance {
    System,
    Light,
    Dark,
}
