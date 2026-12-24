pub mod aero;
pub mod v2;
pub mod v3;
pub mod v4;

use primitives::contract_constants::{
    BASE_UNISWAP_V3_UNIVERSAL_ROUTER_CONTRACT, ETHEREUM_UNISWAP_V3_UNIVERSAL_ROUTER_CONTRACT, OPTIMISM_UNISWAP_V3_UNIVERSAL_ROUTER_CONTRACT, UNICHAIN_UNISWAP_V4_UNIVERSAL_ROUTER_CONTRACT, UNISWAP_PERMIT2_CONTRACT,
    ZKSYNC_UNISWAP_PERMIT2_CONTRACT,
};
use primitives::{Chain, SwapProvider};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UniversalRouterAbi {
    V2,
    V2_1,
}

pub fn get_uniswap_permit2_by_chain(chain: &Chain) -> Option<&'static str> {
    match chain {
        Chain::Ethereum
        | Chain::Optimism
        | Chain::Arbitrum
        | Chain::Polygon
        | Chain::AvalancheC
        | Chain::Base
        | Chain::SmartChain
        | Chain::Celo
        | Chain::Blast
        | Chain::Linea
        | Chain::World
        | Chain::Unichain
        | Chain::Ink
        | Chain::Monad
        | Chain::XLayer
        | Chain::Stable
        | Chain::Robinhood
        | Chain::Tempo
        | Chain::Arc => Some(UNISWAP_PERMIT2_CONTRACT),
        Chain::ZkSync | Chain::Abstract => Some(ZKSYNC_UNISWAP_PERMIT2_CONTRACT),
        _ => None,
    }
}

fn is_uniswap_router(chain: &Chain, contract: &str) -> bool {
    [
        v3::get_uniswap_router_deployment_by_chain(chain).map(|deployment| deployment.universal_router),
        v4::get_uniswap_deployment_by_chain(chain).map(|deployment| deployment.universal_router),
    ]
    .into_iter()
    .flatten()
    .chain(history_only_uniswap_routers(chain).iter().copied())
    .any(|router| router.eq_ignore_ascii_case(contract))
}

fn history_only_uniswap_routers(chain: &Chain) -> &'static [&'static str] {
    match chain {
        Chain::Ethereum => &[ETHEREUM_UNISWAP_V3_UNIVERSAL_ROUTER_CONTRACT, "0x66a9893cC07D91D95644AEDD05D03f95e1dBA8Af", "0x23617e59A5925b2A4Bf75d73ff6711cD0b29De85"],
        Chain::Base => &[BASE_UNISWAP_V3_UNIVERSAL_ROUTER_CONTRACT, "0x6fF5693b99212Da76ad316178A184AB56D299b43", "0xd6145b2D3F379919E8CdEda7B97e37c4b2Ca9c40"],
        Chain::Optimism => &[OPTIMISM_UNISWAP_V3_UNIVERSAL_ROUTER_CONTRACT, "0x851116D9223fabED8E56C0E6b8Ad0c31d98B3507", "0xC09255D86DB563cBc11C2fCf4a0C512e160111B4"],
        Chain::Arbitrum => &["0x5E325eDA8064b456f4781070C0738d849c824258", "0xA51afAFe0263b40EdaEf0Df8781eA9aa03E381a3", "0x2d01411773c8C24805306E89A41F7855C3c4Fe65"],
        Chain::Polygon => &["0xec7BE89e9d109e7e3Fec59c222CF297125FEFda2", "0x1095692A6237d83C6a72F3F5eFEdb9A670C49223", "0xDc264714F68d84CF29BC605589405E78bDBE7C9f"],
        Chain::AvalancheC => &["0x4Dae2f939ACf50408e13d58534Ff8c2776d45265", "0x94b75331AE8d42C1b61065089B7d48FE14aA73b7", "0x661E93cca42AfacB172121EF892830cA3b70F08d"],
        Chain::SmartChain => &["0x4Dae2f939ACf50408e13d58534Ff8c2776d45265", "0x1906c1d672b88cD1B9aC7593301cA990F94Eae07", "0xDc264714F68d84CF29BC605589405E78bDBE7C9f"],
        Chain::Linea => &["0x661E93cca42AfacB172121EF892830cA3b70F08d", "0xDc264714F68d84CF29BC605589405E78bDBE7C9f"],
        Chain::Celo => &["0x643770E279d5D0733F21d6DC03A8efbABf3255B4", "0xcb695bc5D3Aa22cAD1E6DF07801b061a05A0233A", "0xe2023F3FA515cF070e07fD9d51c1d236e07843f4"],
        Chain::World => &["0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D", "0x8ac7bEE993bb44dAb564Ea4bc9EA67Bf9Eb5e743", "0xF025e0Fe9E331A0eF05c2ad3C4E9C64b625cda6f"],
        Chain::Unichain => &[UNICHAIN_UNISWAP_V4_UNIVERSAL_ROUTER_CONTRACT, "0xD1b797D92d87B688193A2B976eFc8D577D204343"],
        Chain::Monad => &["0x0D97Dc33264bfC1c226207428A79b26757fb9dc3", "0xa6CE4F10d83dBdDAc17E68e1837ca9cE6a1b596e"],
        Chain::Ink => &["0x112908daC86e20e7241B0927479Ea3Bf935d1fa0", "0x661E93cca42AfacB172121EF892830cA3b70F08d"],
        Chain::XLayer => &["0x5507749F2c558Bb3E162c6e90c314c092E7372Ff", "0x1cd182C94fcF42277B80DBB9060F88024809E61E"],
        Chain::Tempo => &["0x182a927119D56008d921126764bF884221b10f59"],
        Chain::Arc => &["0x8702463e73f74d0b6765aBceb314Ef07aCb92650"],
        Chain::Hyperliquid => &["0xeD270A1Bcdc63cf1356D695e7f40961d4819d6bF"],
        Chain::Robinhood => &["0x204FAca1764B154221e35c0d20aBb3c525710498"],
        _ => &[],
    }
}

pub fn is_permit2_contract_by_chain(chain: &Chain, contract: &str) -> bool {
    [
        Some(UNISWAP_PERMIT2_CONTRACT),
        get_uniswap_permit2_by_chain(chain),
        v3::get_pancakeswap_router_deployment_by_chain(chain).map(|deployment| deployment.permit2),
        v3::get_oku_deployment_by_chain(chain).map(|deployment| deployment.permit2),
        v3::get_wagmi_router_deployment_by_chain(chain).map(|deployment| deployment.permit2),
    ]
    .into_iter()
    .flatten()
    .any(|permit2| permit2.eq_ignore_ascii_case(contract))
}

pub fn get_provider_by_chain_contract(chain: &Chain, contract: &str) -> Option<SwapProvider> {
    if is_uniswap_router(chain, contract) {
        return Some(SwapProvider::UniswapV3);
    }
    [
        (v3::get_pancakeswap_router_deployment_by_chain(chain).map(|deployment| deployment.universal_router), SwapProvider::PancakeswapV3),
        (v3::get_oku_deployment_by_chain(chain).map(|deployment| deployment.universal_router), SwapProvider::Oku),
        (v3::get_wagmi_router_deployment_by_chain(chain).map(|deployment| deployment.universal_router), SwapProvider::Wagmi),
        (v3::get_aerodrome_router_deployment_by_chain(chain).map(|deployment| deployment.universal_router), SwapProvider::Aerodrome),
    ]
    .into_iter()
    .find_map(|(router, provider)| router.filter(|router| router.eq_ignore_ascii_case(contract)).map(|_| provider))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_permit2_contract_by_chain() {
        for chain in Chain::all() {
            let v3_deployments = [
                v3::get_uniswap_router_deployment_by_chain(&chain),
                v3::get_pancakeswap_router_deployment_by_chain(&chain),
                v3::get_oku_deployment_by_chain(&chain),
                v3::get_wagmi_router_deployment_by_chain(&chain),
                v3::get_aerodrome_router_deployment_by_chain(&chain),
            ];
            let permit2_contracts = v3_deployments
                .into_iter()
                .flatten()
                .map(|deployment| deployment.permit2)
                .chain(v4::get_uniswap_deployment_by_chain(&chain).map(|deployment| deployment.permit2));
            for permit2 in permit2_contracts {
                assert!(is_permit2_contract_by_chain(&chain, permit2), "{chain} {permit2}");
                assert!(is_permit2_contract_by_chain(&chain, &permit2.to_lowercase()), "{chain} {permit2}");
            }
            assert!(is_permit2_contract_by_chain(&chain, UNISWAP_PERMIT2_CONTRACT), "{chain}");
        }

        let pancakeswap_permit2 = v3::get_pancakeswap_router_deployment_by_chain(&Chain::SmartChain).unwrap().permit2;
        assert!(!is_permit2_contract_by_chain(&Chain::Polygon, pancakeswap_permit2));
        assert!(!is_permit2_contract_by_chain(&Chain::Ethereum, ZKSYNC_UNISWAP_PERMIT2_CONTRACT));
        assert!(!is_permit2_contract_by_chain(&Chain::Ethereum, "0x2222222222222222222222222222222222222222"));
    }
}
