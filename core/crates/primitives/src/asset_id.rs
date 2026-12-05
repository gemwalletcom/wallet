use std::fmt;

use num_bigint::BigUint;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::{
    Asset, AssetSubtype, ChainType, EVMChain, EvmNativeCurrency,
    asset_constants::{HYPERCORE_SPOT_HYPE_TOKEN_ID, HYPERCORE_SPOT_USDC_ASSET_ID, TEMPO_PATHUSD_ASSET_ID},
    chain::Chain,
    known_assets,
};

pub const CHAIN_SEPARATOR: &str = "_";
pub const TOKEN_ID_SEPARATOR: &str = "::";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssetId {
    pub chain: Chain,
    pub token_id: Option<String>,
}

impl Serialize for AssetId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for AssetId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum AssetIdInput {
            String(String),
            Object {
                chain: Chain,
                #[serde(alias = "tokenId")]
                token_id: Option<String>,
            },
        }

        match AssetIdInput::deserialize(deserializer)? {
            AssetIdInput::String(value) => AssetId::new(&value).ok_or_else(|| de::Error::custom("Invalid AssetId")),
            AssetIdInput::Object { chain, token_id } => Ok(AssetId { chain, token_id }),
        }
    }
}

impl From<&str> for AssetId {
    fn from(value: &str) -> Self {
        AssetId::new(value).unwrap()
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let str = match &self.token_id {
            Some(token_id) => {
                format!("{}{CHAIN_SEPARATOR}{}", self.chain.as_ref(), token_id)
            }
            None => self.chain.as_ref().to_owned(),
        };
        write!(f, "{str}")
    }
}

impl From<AssetId> for String {
    fn from(value: AssetId) -> Self {
        value.to_string()
    }
}

impl AssetId {
    pub fn new(asset_id: &str) -> Option<Self> {
        match asset_id.split_once(CHAIN_SEPARATOR) {
            Some((chain, token_id)) => Some(AssetId {
                chain: chain.parse().ok()?,
                token_id: Some(token_id.to_string()),
            }),
            None => Some(AssetId {
                chain: asset_id.parse().ok()?,
                token_id: None,
            }),
        }
    }

    pub fn from(chain: Chain, token_id: Option<String>) -> AssetId {
        AssetId { chain, token_id }
    }

    pub fn from_token(chain: Chain, token_id: &str) -> AssetId {
        AssetId { chain, token_id: Some(token_id.to_string()) }
    }

    pub fn token(chain: Chain, token_id: impl Into<String>) -> AssetId {
        AssetId { chain, token_id: Some(token_id.into()) }
    }

    pub fn approval_token(&self) -> Option<&str> {
        self.token_id.as_deref().or_else(|| EVMChain::from_chain(self.chain).and_then(|chain| chain.native_token_contract()))
    }

    pub fn from_chain(chain: Chain) -> AssetId {
        AssetId { chain, token_id: None }
    }

    pub fn sub_token_id(ids: &[String]) -> String {
        ids.join(TOKEN_ID_SEPARATOR)
    }

    pub fn decode_token_id(token_id: &str) -> Vec<String> {
        token_id.split(TOKEN_ID_SEPARATOR).map(ToString::to_string).collect()
    }

    pub fn get_token_id(&self) -> Result<&String, crate::SignerError> {
        self.token_id.as_ref().ok_or_else(|| crate::SignerError::InvalidInput("Token ID required".to_string()))
    }

    pub fn split_sub_token_parts(&self) -> Option<(String, String)> {
        let token_id = self.token_id.as_ref()?;
        let (first, second) = token_id.split_once(TOKEN_ID_SEPARATOR)?;
        Some((first.to_string(), second.to_string()))
    }

    pub fn contract(&self) -> Option<String> {
        match self.chain.chain_type() {
            ChainType::Stellar => self.split_sub_token_parts().map(|(issuer, code)| format!("{code}:{issuer}")),
            ChainType::HyperCore => self.token_components().and_then(|(_, contract, _)| contract),
            ChainType::Ethereum
            | ChainType::Bitcoin
            | ChainType::Solana
            | ChainType::Cosmos
            | ChainType::Ton
            | ChainType::Tron
            | ChainType::Aptos
            | ChainType::Sui
            | ChainType::Xrp
            | ChainType::Near
            | ChainType::Algorand
            | ChainType::Polkadot
            | ChainType::Cardano => self.token_id.clone(),
        }
    }

    pub fn is_native(&self) -> bool {
        self.token_id.is_none()
    }
    pub fn is_token(&self) -> bool {
        self.token_id.is_some()
    }

    pub fn fee_asset_id(&self) -> AssetId {
        match self.chain {
            Chain::Tempo => match self.is_native() {
                true => TEMPO_PATHUSD_ASSET_ID.clone(),
                false => self.clone(),
            },
            Chain::HyperCore => HYPERCORE_SPOT_USDC_ASSET_ID.clone(),
            _ => AssetId::from_chain(self.chain),
        }
    }

    pub fn is_native_mirror(&self) -> bool {
        self.native_mirror_exponent().is_some()
    }

    pub fn mirror_to_native(self, value: BigUint) -> (AssetId, BigUint) {
        match self.native_mirror_exponent() {
            Some(exponent) => (AssetId::from_chain(self.chain), value * BigUint::from(10u32).pow(exponent)),
            None => (self, value),
        }
    }

    fn native_mirror_exponent(&self) -> Option<u32> {
        let token_id = self.token_id.as_deref()?;
        let (token, decimals) = match self.chain {
            Chain::HyperCore => (HYPERCORE_SPOT_HYPE_TOKEN_ID, known_assets::HYPERCORE_SPOT_HYPE.decimals),
            _ => match EVMChain::from_chain(self.chain)?.native_currency() {
                EvmNativeCurrency::Mirrored { token, decimals } => (token, decimals),
                EvmNativeCurrency::Wrapped(_) | EvmNativeCurrency::Token(_) | EvmNativeCurrency::None => return None,
            },
        };
        if token != token_id {
            return None;
        }
        Asset::from_chain(self.chain).decimals.checked_sub(decimals)
    }

    pub fn token_subtype(&self) -> AssetSubtype {
        if self.is_native() { AssetSubtype::NATIVE } else { AssetSubtype::TOKEN }
    }

    pub fn default_rank(&self) -> i32 {
        match self.token_subtype() {
            AssetSubtype::NATIVE => self.chain.rank(),
            AssetSubtype::TOKEN => known_assets::default_token_rank(self),
        }
    }

    pub fn token_components(&self) -> Option<(String, Option<String>, Option<i32>)> {
        let token_id = self.token_id.as_ref()?;
        let parts = AssetId::decode_token_id(token_id);
        if parts.is_empty() {
            return None;
        }

        let symbol = parts[0].clone();
        let contract = parts.get(1).and_then(|value| (!value.is_empty()).then(|| value.clone()));
        let index = parts.get(2).and_then(|value| value.parse::<i32>().ok());

        Some((symbol, contract, index))
    }
}

pub trait AssetIdVecExt {
    fn ids(&self) -> Vec<String>;
}

impl AssetIdVecExt for Vec<AssetId> {
    fn ids(&self) -> Vec<String> {
        self.iter().map(ToString::to_string).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset_constants::{ARC_EURC_ASSET_ID, ARC_USDC_ASSET_ID, ETHEREUM_USDT_ASSET_ID, ETHEREUM_USDT_TOKEN_ID, HYPERCORE_SPOT_HYPE_ASSET_ID, STABLE_USDT0_ASSET_ID, STELLAR_USDC_ASSET_ID, TEMPO_USDT0_ASSET_ID};

    #[test]
    fn test_fee_asset_id() {
        assert_eq!(ETHEREUM_USDT_ASSET_ID.fee_asset_id(), AssetId::from_chain(Chain::Ethereum));
        assert_eq!(AssetId::from_chain(Chain::Bitcoin).fee_asset_id(), AssetId::from_chain(Chain::Bitcoin));
        assert_eq!(TEMPO_USDT0_ASSET_ID.fee_asset_id(), TEMPO_USDT0_ASSET_ID.clone(), "Tempo charges the fee in the token it moves");
        assert_eq!(AssetId::from_chain(Chain::Tempo).fee_asset_id(), TEMPO_PATHUSD_ASSET_ID.clone(), "Tempo has no chain coin and defaults to pathUSD");
        assert_eq!(AssetId::from_chain(Chain::HyperCore).fee_asset_id(), HYPERCORE_SPOT_USDC_ASSET_ID.clone(), "HyperCore charges its fees in spot USDC");
    }

    #[test]
    fn test_new_asset_id_with_coin() {
        let asset_id = AssetId::new("ethereum").unwrap();
        assert_eq!(asset_id.chain, Chain::Ethereum);
        assert_eq!(asset_id.token_id, None);
    }

    #[test]
    fn test_new_asset_id_with_coin_and_token() {
        let asset_id = AssetId::new("ethereum_0x1234567890abcdef").unwrap();
        assert_eq!(asset_id.chain, Chain::Ethereum);
        assert_eq!(asset_id.token_id, Some("0x1234567890abcdef".to_owned()));
    }

    #[test]
    fn test_new_asset_id_with_coin_and_token_extra_underscore() {
        let asset_id = AssetId::new("ton_EQAvlWFDxGF2lXm67y4yzC17wYKD9A0guwPkMs1gOsM__NOT").unwrap();
        assert_eq!(asset_id.chain, Chain::Ton);
        assert_eq!(asset_id.token_id, Some("EQAvlWFDxGF2lXm67y4yzC17wYKD9A0guwPkMs1gOsM__NOT".to_owned()));
    }

    #[test]
    fn test_deserialize_asset_id_object_camel_case() {
        let asset_id: AssetId = serde_json::from_str(r#"{"chain":"solana","tokenId":"BPxxfRCXkUVhig4HS1Lh7kZqV6SPJhzfEk4x6fVBjPCy"}"#).unwrap();
        assert_eq!(asset_id.chain, Chain::Solana);
        assert_eq!(asset_id.token_id, Some("BPxxfRCXkUVhig4HS1Lh7kZqV6SPJhzfEk4x6fVBjPCy".to_string()));
    }

    #[test]
    fn test_deserialize_asset_id_object_native() {
        let asset_id: AssetId = serde_json::from_str(r#"{"chain":"ethereum"}"#).unwrap();
        assert_eq!(asset_id.chain, Chain::Ethereum);
        assert_eq!(asset_id.token_id, None);
    }

    #[test]
    fn test_mirror_to_native() {
        let value = BigUint::from(5_000_000u64);

        assert_eq!(ARC_USDC_ASSET_ID.clone().mirror_to_native(value.clone()), (AssetId::from_chain(Chain::Arc), BigUint::from(5_000_000_000_000_000_000u64)));
        assert_eq!(ARC_EURC_ASSET_ID.clone().mirror_to_native(value.clone()), (ARC_EURC_ASSET_ID.clone(), value.clone()));
        assert_eq!(STABLE_USDT0_ASSET_ID.clone().mirror_to_native(value.clone()), (AssetId::from_chain(Chain::Stable), BigUint::from(5_000_000_000_000_000_000u64)));
        assert_eq!(HYPERCORE_SPOT_HYPE_ASSET_ID.clone().mirror_to_native(value.clone()), (AssetId::from_chain(Chain::HyperCore), value.clone()));
        assert_eq!(HYPERCORE_SPOT_USDC_ASSET_ID.clone().mirror_to_native(value.clone()), (HYPERCORE_SPOT_USDC_ASSET_ID.clone(), value.clone()));
        assert_eq!(AssetId::from_chain(Chain::Arc).mirror_to_native(value.clone()), (AssetId::from_chain(Chain::Arc), value));
    }

    #[test]
    fn test_sub_token_id() {
        let result = AssetId::sub_token_id(&["test".to_string()]);
        assert_eq!(result, "test");

        let result = AssetId::sub_token_id(&["perpetual".to_string(), "BTC".to_string()]);
        assert_eq!(result, "perpetual::BTC");

        let result = AssetId::sub_token_id(&["type".to_string(), "subtype".to_string(), "coin".to_string()]);
        assert_eq!(result, "type::subtype::coin");

        let result = AssetId::sub_token_id(&[]);
        assert_eq!(result, "");

        let asset_id = AssetId::from(Chain::HyperCore, Some(AssetId::sub_token_id(&["perpetual".to_string(), "ETH".to_string()])));
        assert_eq!(asset_id.chain, Chain::HyperCore);
        assert_eq!(asset_id.token_id, Some("perpetual::ETH".to_string()));
        assert_eq!(asset_id.to_string(), "hypercore_perpetual::ETH");
    }

    #[test]
    fn test_approval_token() {
        assert_eq!(AssetId::from_token(Chain::Ethereum, "0xtoken").approval_token(), Some("0xtoken"));
        assert_eq!(AssetId::from_chain(Chain::Ethereum).approval_token(), None);
        assert_eq!(AssetId::from_chain(Chain::Celo).approval_token(), EVMChain::Celo.native_token_contract(), "a coin that is also a token approves its own token");
        assert!(AssetId::from_chain(Chain::Celo).approval_token().is_some());
        assert_eq!(AssetId::from_chain(Chain::Solana).approval_token(), None);
    }

    #[test]
    fn test_contract() {
        assert_eq!(STELLAR_USDC_ASSET_ID.contract().unwrap(), "USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN");
        assert_eq!(HYPERCORE_SPOT_HYPE_ASSET_ID.contract().unwrap(), "0x0d01dc56dcaaca66ad901c959b4011ec");
        assert_eq!(ETHEREUM_USDT_ASSET_ID.contract().unwrap(), ETHEREUM_USDT_TOKEN_ID);
    }

    #[test]
    fn test_decode_token_id() {
        assert_eq!(AssetId::decode_token_id("USDC"), vec!["USDC"]);
        assert_eq!(AssetId::decode_token_id("USDC::0x6d1e7cde53ba9467b783cb7c530ce054::0"), vec!["USDC", "0x6d1e7cde53ba9467b783cb7c530ce054", "0"]);
        assert_eq!(AssetId::decode_token_id("perpetual::BTC"), vec!["perpetual", "BTC"]);
        assert_eq!(AssetId::decode_token_id(""), vec![""]);
    }
}
