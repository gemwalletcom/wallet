use gem_evm::{constants::DEFAULT_SWAP_GAS_LIMIT, provider::preload_mapper::calculate_gas_limit_with_increase};
use num_bigint::BigInt;
use primitives::Chain;

const ROUTER_GAS_LIMIT: u64 = 500_000;
const TEMPO_ROUTER_GAS_LIMIT: u64 = 1_200_000;
const HIGH_SWAP_GAS_LIMIT: u64 = 900_000;

pub fn swap_gas_limit(chain: Chain, gas_estimate: Option<u64>) -> BigInt {
    match gas_estimate {
        Some(gas_estimate) => router_gas_limit(chain) + calculate_gas_limit_with_increase(gas_estimate.into()),
        None => unquoted_swap_gas_limit(chain).into(),
    }
}

fn router_gas_limit(chain: Chain) -> u64 {
    match chain {
        Chain::Tempo => TEMPO_ROUTER_GAS_LIMIT,
        _ => ROUTER_GAS_LIMIT,
    }
}

fn unquoted_swap_gas_limit(chain: Chain) -> u64 {
    match chain {
        Chain::Base | Chain::Polygon => HIGH_SWAP_GAS_LIMIT,
        _ => DEFAULT_SWAP_GAS_LIMIT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_swap_gas_limit() {
        assert_eq!(swap_gas_limit(Chain::Ethereum, Some(3_453_767)), BigInt::from(5_680_650), "a route through many ticks needed 3,580,000");
        assert_eq!(swap_gas_limit(Chain::Polygon, Some(57_243)), BigInt::from(585_864));
        assert_eq!(
            swap_gas_limit(Chain::Tempo, Some(37_619)),
            BigInt::from(1_256_428),
            "a first swap stores new balances and a permit, 1,136,000 without the route"
        );
        assert_eq!(swap_gas_limit(Chain::Base, None), BigInt::from(900_000), "V2 and Solidly pools quote no gas");
        assert_eq!(swap_gas_limit(Chain::Ethereum, None), BigInt::from(500_000));
    }
}
