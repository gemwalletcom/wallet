use std::fmt;

use model_derive::Model;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter, EnumString, IntoEnumIterator};

use crate::chain_config::{ChainConfig, NO_NATIVE_ASSET_RANK, StakeChainConfig, get_chain_config};
use crate::{AssetId, AssetType, ChainType, FeeUnitType, PerpetualProvider};

#[derive(Copy, Clone, Serialize, Deserialize, EnumIter, AsRefStr, EnumString, PartialEq, Ord, PartialOrd, Eq, Hash, Model)]
#[model(swift = "Equatable, CaseIterable, Sendable, Hashable")]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Chain {
    Bitcoin,
    BitcoinCash,
    Litecoin,
    Ethereum,
    SmartChain,
    Solana,
    Polygon,
    Thorchain,
    Mayachain,
    Cosmos,
    Osmosis,
    Arbitrum,
    Ton,
    Tron,
    Doge,
    Dash,
    Zcash,
    Optimism,
    Aptos,
    Base,
    AvalancheC,
    Sui,
    Xrp,
    OpBNB,
    Fantom,
    Gnosis,
    Celestia,
    Injective,
    Sei,
    SeiEvm,
    Manta,
    Blast,
    Noble,
    ZkSync,
    Linea,
    Mantle,
    Celo,
    Near,
    World,
    Stellar,
    Sonic,
    Algorand,
    Polkadot,
    Plasma,
    Cardano,
    Abstract,
    Berachain,
    Ink,
    Unichain,
    Hyperliquid,
    HyperCore,
    Monad,
    XLayer,
    Robinhood,
    Stable,
    Tempo,
    Arc,
    Lightning,
}

impl fmt::Debug for Chain {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.as_ref())
    }
}

impl fmt::Display for Chain {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.as_ref())
    }
}

impl Chain {
    pub fn config(&self) -> &'static ChainConfig {
        get_chain_config(*self)
    }

    pub fn as_denom(&self) -> Option<&str> {
        self.config().denom.as_deref()
    }

    pub fn as_asset_id(&self) -> AssetId {
        AssetId::from_chain(*self)
    }

    pub fn network_id(&self) -> &str {
        self.config().network_id
    }

    pub fn network_id_value(&self) -> Option<u64> {
        let network_id = self.network_id();
        network_id.parse().ok().or_else(|| network_id.strip_prefix("0x").and_then(|hex| u64::from_str_radix(hex, 16).ok()))
    }

    pub fn from_chain_id(chain_id: u64) -> Option<Self> {
        Self::iter().find(|&chain| chain.network_id_value().is_some_and(|network_id| network_id == chain_id))
    }

    pub fn is_utxo(&self) -> bool {
        self.config().is_utxo
    }

    pub fn as_slip44(&self) -> i64 {
        self.config().slip44
    }

    pub fn chain_type(&self) -> ChainType {
        self.config().chain_type.clone()
    }

    pub fn fee_unit_type(&self) -> FeeUnitType {
        match self.chain_type() {
            ChainType::Bitcoin => FeeUnitType::SatVb,
            ChainType::Ethereum => FeeUnitType::Gwei,
            _ => FeeUnitType::Native,
        }
    }

    pub fn default_asset_type(&self) -> Option<AssetType> {
        self.config().default_asset_type.clone()
    }

    pub fn account_activation_fee(&self) -> Option<i32> {
        self.config().account_activation_fee
    }

    pub fn token_activation_fee(&self) -> Option<i32> {
        self.config().token_activation_fee
    }

    pub fn minimum_account_balance(&self) -> Option<u64> {
        self.config().minimum_account_balance
    }

    pub fn is_swap_supported(&self) -> bool {
        self.config().is_swap_supported
    }

    pub fn is_indexed(&self) -> bool {
        match self.chain_type() {
            ChainType::Lightning => false,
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
            | ChainType::Stellar
            | ChainType::Algorand
            | ChainType::Polkadot
            | ChainType::Cardano
            | ChainType::HyperCore => true,
        }
    }

    pub fn price_chain(&self) -> Chain {
        match self.chain_type() {
            ChainType::Lightning => Chain::Bitcoin,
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
            | ChainType::Stellar
            | ChainType::Algorand
            | ChainType::Polkadot
            | ChainType::Cardano
            | ChainType::HyperCore => *self,
        }
    }

    pub fn stake_config(&self) -> Option<&'static StakeChainConfig> {
        self.config().stake.as_ref()
    }

    pub fn is_stake_supported(&self) -> bool {
        self.stake_config().is_some()
    }

    pub fn is_nft_supported(&self) -> bool {
        self.config().is_nft_supported
    }

    pub fn block_time(&self) -> u32 {
        self.config().block_time
    }

    pub fn rank(&self) -> i32 {
        self.config().rank
    }

    pub fn has_native_asset(&self) -> bool {
        self.rank() != NO_NATIVE_ASSET_RANK
    }

    pub fn all() -> Vec<Self> {
        Self::iter().filter(|chain| !chain.is_deprecated()).collect::<Vec<_>>()
    }

    pub fn deprecated() -> Vec<Self> {
        vec![Self::Blast]
    }

    pub fn is_deprecated(&self) -> bool {
        Self::deprecated().contains(self)
    }

    pub fn stakeable() -> Vec<Self> {
        Self::all().into_iter().filter(Chain::is_stake_supported).collect()
    }

    pub fn perpetual_chains() -> Vec<Self> {
        PerpetualProvider::iter().map(|provider| provider.chain()).collect()
    }

    pub fn perpetual_provider(&self) -> Option<PerpetualProvider> {
        PerpetualProvider::iter().find(|provider| provider.chain() == *self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chain_type_resolves_to_its_sub_chain() {
        for chain in Chain::all() {
            match chain.chain_type() {
                ChainType::Bitcoin => assert!(crate::BitcoinChain::from_chain(chain).is_some(), "{chain} has no BitcoinChain"),
                ChainType::Ethereum => assert!(crate::EVMChain::from_chain(chain).is_some(), "{chain} has no EVMChain"),
                ChainType::Cosmos => assert!(crate::chain_cosmos::CosmosChain::from_chain(chain).is_some(), "{chain} has no CosmosChain"),
                _ => {}
            }
        }
    }

    #[test]
    fn test_mayachain_swap_not_supported() {
        assert!(!Chain::Mayachain.is_swap_supported());
    }

    #[test]
    fn test_robinhood_swap_supported() {
        assert!(Chain::Robinhood.is_swap_supported());
    }

    #[test]
    fn test_near_token_asset_type() {
        assert_eq!(Chain::Near.default_asset_type(), Some(AssetType::TOKEN));
    }

    #[test]
    fn test_deprecated_chains_leave_all() {
        assert!(Chain::deprecated().iter().all(|chain| !Chain::all().contains(chain)));
        assert_eq!("blast".parse::<Chain>().unwrap(), Chain::Blast);
        assert!(Chain::all().contains(&Chain::SeiEvm));
    }

    #[test]
    fn test_from_chain_id_supports_hex_network_id() {
        assert_eq!(Chain::from_chain_id(728_126_428), Some(Chain::Tron));
    }
}
