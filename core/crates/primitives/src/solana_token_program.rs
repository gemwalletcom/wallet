use crate::{AssetType, solana_rent::rent_exempt_minimum};
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumString};

const TOKEN_ACCOUNT_SPACE: u64 = 165;
const TOKEN_2022_ACCOUNT_MAX_SPACE: u64 = 195;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, AsRefStr, EnumString)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum SolanaTokenProgramId {
    Token,
    Token2022,
}

impl SolanaTokenProgramId {
    pub fn from_asset_type(asset_type: &AssetType) -> Option<Self> {
        match asset_type {
            AssetType::SPL => Some(Self::Token),
            AssetType::SPL2022 => Some(Self::Token2022),
            _ => None,
        }
    }

    pub fn asset_type(&self) -> AssetType {
        match self {
            Self::Token => AssetType::SPL,
            Self::Token2022 => AssetType::SPL2022,
        }
    }

    pub fn account_rent(&self) -> u64 {
        match self {
            Self::Token => rent_exempt_minimum(TOKEN_ACCOUNT_SPACE),
            Self::Token2022 => rent_exempt_minimum(TOKEN_2022_ACCOUNT_MAX_SPACE),
        }
    }
}
