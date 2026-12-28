use model_derive::Model;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter, EnumString, IntoEnumIterator, IntoStaticStr};

#[derive(Copy, Clone, Debug, Serialize, Deserialize, AsRefStr, EnumString, EnumIter, IntoStaticStr, PartialEq, Eq, Hash, Model)]
#[model(swift = "Equatable, CaseIterable, Sendable")]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Platform {
    IOS,
    Android,
}

impl Platform {
    pub fn all() -> Vec<Self> {
        Self::iter().collect()
    }

    pub fn as_i32(&self) -> i32 {
        match self {
            Platform::IOS => 1,
            Platform::Android => 2,
        }
    }

    pub fn from_i32(value: i32) -> Option<Self> {
        Self::iter().find(|platform| platform.as_i32() == value)
    }
}
