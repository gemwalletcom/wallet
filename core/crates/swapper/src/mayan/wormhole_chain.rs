use crate::SwapperError;
use primitives::Chain;
use std::str::FromStr;
use strum::{AsRefStr, EnumString, IntoStaticStr};

macro_rules! wormhole_chains {
    ($($variant:ident => { id: $id:expr, chain: $chain:path }),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, AsRefStr, EnumString, IntoStaticStr)]
        #[strum(serialize_all = "lowercase")]
        pub(in crate::mayan) enum WormholeChain {
            $($variant,)+
        }

        impl WormholeChain {
            pub(in crate::mayan) fn from_name(name: &str) -> Result<Self, SwapperError> {
                Self::from_str(name).map_err(|_| SwapperError::NotSupportedChain)
            }

            fn from_id(chain_id: u16) -> Option<Self> {
                match chain_id {
                    $($id => Some(Self::$variant),)+
                    _ => None,
                }
            }

            fn from_chain(chain: Chain) -> Option<Self> {
                match chain {
                    $($chain => Some(Self::$variant),)+
                    _ => None,
                }
            }

            pub(in crate::mayan) const fn id(self) -> u16 {
                match self {
                    $(Self::$variant => $id,)+
                }
            }

            const fn chain(self) -> Chain {
                match self {
                    $(Self::$variant => $chain,)+
                }
            }
        }
    };
}

wormhole_chains! {
    Solana => { id: 1, chain: Chain::Solana },
    Ethereum => { id: 2, chain: Chain::Ethereum },
    Bsc => { id: 4, chain: Chain::SmartChain },
    Polygon => { id: 5, chain: Chain::Polygon },
    Avalanche => { id: 6, chain: Chain::AvalancheC },
    Fantom => { id: 10, chain: Chain::Fantom },
    Ton => { id: 13, chain: Chain::Ton },
    Celo => { id: 14, chain: Chain::Celo },
    Near => { id: 15, chain: Chain::Near },
    Sui => { id: 21, chain: Chain::Sui },
    Aptos => { id: 22, chain: Chain::Aptos },
    Arbitrum => { id: 23, chain: Chain::Arbitrum },
    Optimism => { id: 24, chain: Chain::Optimism },
    Base => { id: 30, chain: Chain::Base },
    Linea => { id: 38, chain: Chain::Linea },
    Berachain => { id: 39, chain: Chain::Berachain },
    Unichain => { id: 44, chain: Chain::Unichain },
    World => { id: 45, chain: Chain::World },
    Hyperevm => { id: 47, chain: Chain::Hyperliquid },
    Monad => { id: 48, chain: Chain::Monad },
    Sonic => { id: 52, chain: Chain::Sonic },
    Plasma => { id: 58, chain: Chain::Plasma },
    Hypercore => { id: 65000, chain: Chain::HyperCore },
}

pub fn chain_from_id(chain_id: u16) -> Option<Chain> {
    WormholeChain::from_id(chain_id).map(WormholeChain::chain)
}

pub fn chain_for_name(chain: &str) -> Result<Chain, SwapperError> {
    WormholeChain::from_name(chain).map(WormholeChain::chain)
}

pub fn id_for_name(chain: &str) -> Result<u16, SwapperError> {
    WormholeChain::from_name(chain).map(WormholeChain::id)
}

pub fn name_for_chain(chain: Chain) -> Result<&'static str, SwapperError> {
    WormholeChain::from_chain(chain).map(<&'static str>::from).ok_or(SwapperError::NotSupportedChain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chain_from_id() {
        assert_eq!(chain_from_id(1), Some(Chain::Solana));
        assert_eq!(chain_from_id(2), Some(Chain::Ethereum));
        assert_eq!(chain_from_id(13), Some(Chain::Ton));
        assert_eq!(chain_from_id(21), Some(Chain::Sui));
        assert_eq!(chain_from_id(30), Some(Chain::Base));
        assert_eq!(chain_from_id(9999), None);
    }

    #[test]
    fn test_id_for_name() {
        assert_eq!(id_for_name("solana").unwrap(), 1);
        assert_eq!(id_for_name("ethereum").unwrap(), 2);
        assert_eq!(id_for_name("bsc").unwrap(), 4);
        assert_eq!(id_for_name("sui").unwrap(), 21);
        assert_eq!(id_for_name("base").unwrap(), 30);
        assert_eq!(id_for_name("hyperevm").unwrap(), 47);
        assert_eq!(id_for_name("hypercore").unwrap(), 65000);
        assert_eq!(id_for_name("bitcoin").unwrap_err(), SwapperError::NotSupportedChain);
    }

    #[test]
    fn test_chain_for_name() {
        assert_eq!(chain_for_name("solana").unwrap(), Chain::Solana);
        assert_eq!(chain_for_name("ethereum").unwrap(), Chain::Ethereum);
        assert_eq!(chain_for_name("avalanche").unwrap(), Chain::AvalancheC);
        assert_eq!(chain_for_name("hyperevm").unwrap(), Chain::Hyperliquid);
        assert_eq!(chain_for_name("bitcoin").unwrap_err(), SwapperError::NotSupportedChain);
    }

    #[test]
    fn test_name_for_chain() {
        assert_eq!(name_for_chain(Chain::SmartChain).unwrap(), "bsc");
        assert_eq!(name_for_chain(Chain::AvalancheC).unwrap(), "avalanche");
        assert_eq!(name_for_chain(Chain::Hyperliquid).unwrap(), "hyperevm");
        assert_eq!(name_for_chain(Chain::HyperCore).unwrap(), "hypercore");
        assert_eq!(name_for_chain(Chain::Bitcoin).unwrap_err(), SwapperError::NotSupportedChain);
    }

    #[test]
    fn test_wormhole_chain_names() {
        assert_eq!(WormholeChain::Bsc.as_ref(), "bsc");
        assert_eq!(WormholeChain::Avalanche.as_ref(), "avalanche");
        assert_eq!(WormholeChain::Hyperevm.as_ref(), "hyperevm");
        assert_eq!(WormholeChain::Hypercore.as_ref(), "hypercore");
        assert_eq!(WormholeChain::from_name("bitcoin").unwrap_err(), SwapperError::NotSupportedChain);
    }
}
