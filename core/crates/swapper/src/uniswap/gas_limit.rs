use gem_evm::constants::DEFAULT_SWAP_GAS_LIMIT;
use primitives::Chain;

const HIGH_SWAP_GAS_LIMIT: u64 = 900_000;

pub fn swap_gas_limit(chain: Chain) -> u64 {
    match chain {
        Chain::Base | Chain::Celo | Chain::Monad | Chain::OpBNB | Chain::Polygon | Chain::Tempo => HIGH_SWAP_GAS_LIMIT,
        _ => DEFAULT_SWAP_GAS_LIMIT,
    }
}
