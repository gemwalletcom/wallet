use serde::{Deserialize, Serialize};
use strum::{AsRefStr, Display, EnumIter, EnumString, IntoEnumIterator};

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, Serialize, Deserialize, AsRefStr, Display, EnumString, EnumIter)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum ListProviderName {
    Coingecko,
}

impl ListProviderName {
    pub fn all() -> Vec<Self> {
        Self::iter().collect()
    }
}
