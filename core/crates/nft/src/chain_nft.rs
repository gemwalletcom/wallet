use primitives::Chain;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter, EnumString, IntoEnumIterator};

#[derive(Copy, Clone, Debug, Serialize, Deserialize, EnumIter, AsRefStr, EnumString, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum NFTChain {
    Ethereum,
    Polygon,
    Solana,
    SmartChain,
    Ton,
    Arc,
}

impl NFTChain {
    pub fn all() -> Vec<NFTChain> {
        NFTChain::iter().collect()
    }
}

impl From<NFTChain> for Chain {
    fn from(chain: NFTChain) -> Self {
        match chain {
            NFTChain::Ethereum => Chain::Ethereum,
            NFTChain::Polygon => Chain::Polygon,
            NFTChain::Solana => Chain::Solana,
            NFTChain::SmartChain => Chain::SmartChain,
            NFTChain::Ton => Chain::Ton,
            NFTChain::Arc => Chain::Arc,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn test_all_matches_the_supported_chains() {
        let supported = Chain::all().into_iter().filter(Chain::is_nft_supported).collect::<HashSet<_>>();

        assert_eq!(NFTChain::all().into_iter().map(Chain::from).collect::<HashSet<_>>(), supported);
    }
}
