use primitives::{Chain, EVMChain};

pub fn map_chain(chain: Chain) -> Result<u64, String> {
    match EVMChain::from_chain(chain) {
        Some(
            chain @ (EVMChain::Ethereum
            | EVMChain::Polygon
            | EVMChain::Arbitrum
            | EVMChain::Optimism
            | EVMChain::Base
            | EVMChain::Gnosis
            | EVMChain::Celo
            | EVMChain::World
            | EVMChain::Unichain
            | EVMChain::Ink
            | EVMChain::Robinhood
            | EVMChain::Arc),
        ) => Ok(chain.chain_id()),
        _ => Err(format!("Unsupported Blockscout chain: {chain}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_chain() {
        assert_eq!(map_chain(Chain::Ethereum), Ok(1));
        assert_eq!(map_chain(Chain::Arc), Ok(EVMChain::Arc.chain_id()));
        assert!(map_chain(Chain::SmartChain).is_err());
        assert!(map_chain(Chain::Tron).is_err());
    }
}
