use std::sync::LazyLock;

use crate::{AssetId, Chain};

pub const ARBITRUM_ACX_TOKEN_ID: &str = "0x53691596d1BCe8CEa565b84d4915e69e03d9C99d";
pub static ARBITRUM_ACX_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arbitrum, ARBITRUM_ACX_TOKEN_ID));

pub const ETHEREUM_ACX_TOKEN_ID: &str = "0x44108f0223A3C3028F5Fe7AEC7f9bb2E66beF82F";
pub static ETHEREUM_ACX_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_ACX_TOKEN_ID));

pub const OPTIMISM_ACX_TOKEN_ID: &str = "0xFf733b2A3557a7ed6697007ab5D11B79FdD1b76B";
pub static OPTIMISM_ACX_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Optimism, OPTIMISM_ACX_TOKEN_ID));

pub const POLYGON_ACX_TOKEN_ID: &str = "0xF328b73B6c685831F238c30a23Fc19140CB4D8FC";
pub static POLYGON_ACX_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Polygon, POLYGON_ACX_TOKEN_ID));

pub const ARBITRUM_ARB_TOKEN_ID: &str = "0x912CE59144191C1204E64559FE8253a0e49E6548";
pub static ARBITRUM_ARB_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arbitrum, ARBITRUM_ARB_TOKEN_ID));

pub const SMARTCHAIN_CAKE_TOKEN_ID: &str = "0x0E09FaBB73Bd3Ade0a17ECC321fD13a19e81cE82";
pub static SMARTCHAIN_CAKE_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::SmartChain, SMARTCHAIN_CAKE_TOKEN_ID));

pub const ETHEREUM_XAUT_TOKEN_ID: &str = "0x68749665FF8D2d112Fa859AA293F07A622782F38";
pub static ETHEREUM_XAUT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_XAUT_TOKEN_ID));
pub const ETHEREUM_WSTETH_TOKEN_ID: &str = "0x7f39C581F595B53c5cb19bD0b3f8dA6c935E2Ca0";
pub static ETHEREUM_WSTETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_WSTETH_TOKEN_ID));

pub const ETHEREUM_DAI_TOKEN_ID: &str = "0x6B175474E89094C44Da98b954EedeAC495271d0F";
pub static ETHEREUM_DAI_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_DAI_TOKEN_ID));

pub const LINEA_LINEA_TOKEN_ID: &str = "0x1789e0043623282D5DCc7F213d703C6D8BAfBB04";
pub static LINEA_LINEA_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Linea, LINEA_LINEA_TOKEN_ID));

pub const UNICHAIN_DAI_TOKEN_ID: &str = "0x20CAb320A855b39F724131C69424240519573f81";
pub static UNICHAIN_DAI_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Unichain, UNICHAIN_DAI_TOKEN_ID));

pub const SMARTCHAIN_ETH_TOKEN_ID: &str = "0x2170Ed0880ac9A755fd29B2688956BD959F933F8";
pub static SMARTCHAIN_ETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::SmartChain, SMARTCHAIN_ETH_TOKEN_ID));
pub const SMARTCHAIN_BTCB_TOKEN_ID: &str = "0x7130d2A12B9BCbFAe4f2634d864A1Ee1Ce3Ead9c";
pub static SMARTCHAIN_BTCB_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::SmartChain, SMARTCHAIN_BTCB_TOKEN_ID));

pub const ARBITRUM_USDC_TOKEN_ID: &str = "0xaf88d065e77c8cC2239327C5EDb3A432268e5831";
pub static ARBITRUM_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arbitrum, ARBITRUM_USDC_TOKEN_ID));

pub const BASE_USDC_TOKEN_ID: &str = "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913";
pub static BASE_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Base, BASE_USDC_TOKEN_ID));

pub const BASE_USDT_TOKEN_ID: &str = "0xfde4C96c8593536E31F229EA8f37b2ADa2699bb2";
pub static BASE_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Base, BASE_USDT_TOKEN_ID));

pub const ETHEREUM_USDC_TOKEN_ID: &str = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
pub static ETHEREUM_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_USDC_TOKEN_ID));

pub const OPTIMISM_USDC_TOKEN_ID: &str = "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85";
pub static OPTIMISM_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Optimism, OPTIMISM_USDC_TOKEN_ID));

pub const POLYGON_USDC_TOKEN_ID: &str = "0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359";
pub static POLYGON_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Polygon, POLYGON_USDC_TOKEN_ID));

pub const CELO_USDC_TOKEN_ID: &str = "0xcebA9300f2b948710d2653dD7B07f33A8B32118C";
pub static CELO_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Celo, CELO_USDC_TOKEN_ID));

pub const GNOSIS_USDC_TOKEN_ID: &str = "0x2a22f9c3b484c3629090FeED35F17Ff8F88f76F0";
pub static GNOSIS_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Gnosis, GNOSIS_USDC_TOKEN_ID));

pub const MANTLE_USDC_TOKEN_ID: &str = "0x09Bc4E0D864854c6aFB6eB9A9cdF58aC190D0dF9";
pub static MANTLE_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Mantle, MANTLE_USDC_TOKEN_ID));

pub const INK_USDC_TOKEN_ID: &str = "0x2D270e6886d130D724215A266106e6832161EAEd";
pub static INK_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ink, INK_USDC_TOKEN_ID));

pub const SOLANA_USDC_TOKEN_ID: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
pub static SOLANA_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_USDC_TOKEN_ID));

pub const NEAR_USDC_TOKEN_ID: &str = "17208628f84f5d6ad33f0da3bbbeb27ffcb398eac501a31bd6ad2011e36133a1";
pub static NEAR_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Near, NEAR_USDC_TOKEN_ID));

pub const UNICHAIN_USDC_TOKEN_ID: &str = "0x078D782b760474a361dDA0AF3839290b0EF57AD6";
pub static UNICHAIN_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Unichain, UNICHAIN_USDC_TOKEN_ID));

pub const HYPEREVM_USDC_TOKEN_ID: &str = "0xb88339CB7199b77E23DB6E890353E22632Ba630f";
pub static HYPEREVM_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Hyperliquid, HYPEREVM_USDC_TOKEN_ID));

pub const MONAD_USDC_TOKEN_ID: &str = "0x754704Bc059F8C67012fEd69BC8A327a5aafb603";
pub static MONAD_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Monad, MONAD_USDC_TOKEN_ID));

pub const SMARTCHAIN_USDC_TOKEN_ID: &str = "0x8AC76a51cc950d9822D68b83fE1Ad97B32Cd580d";
pub static SMARTCHAIN_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::SmartChain, SMARTCHAIN_USDC_TOKEN_ID));

pub const AVALANCHE_USDC_TOKEN_ID: &str = "0xB97EF9Ef8734C71904D8002F8b6Bc66Dd9c48a6E";
pub static AVALANCHE_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::AvalancheC, AVALANCHE_USDC_TOKEN_ID));

pub const ZKSYNC_USDC_TOKEN_ID: &str = "0x1d17CBcF0D6D143135aE902365D2E5e2A16538D4";
pub static ZKSYNC_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::ZkSync, ZKSYNC_USDC_TOKEN_ID));

pub const SUI_USDC_TOKEN_ID: &str = "0xdba34672e30cb065b1f93e3ab55318768fd6fef66c15942c9f7cb846e2f900e7::usdc::USDC";
pub static SUI_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Sui, SUI_USDC_TOKEN_ID));

pub const ARBITRUM_USDC_E_TOKEN_ID: &str = "0xFF970A61A04b1cA14834A43f5dE4533eBDDB5CC8";
pub static ARBITRUM_USDC_E_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arbitrum, ARBITRUM_USDC_E_TOKEN_ID));

pub const LINEA_USDC_E_TOKEN_ID: &str = "0x176211869cA2b568f2A7D4EE941E073a821EE1ff";
pub static LINEA_USDC_E_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Linea, LINEA_USDC_E_TOKEN_ID));

pub const OPTIMISM_USDC_E_TOKEN_ID: &str = "0x7F5c764cBc14f9669B88837ca1490cCa17c31607";
pub static OPTIMISM_USDC_E_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Optimism, OPTIMISM_USDC_E_TOKEN_ID));

pub const POLYGON_USDC_E_TOKEN_ID: &str = "0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174";
pub static POLYGON_USDC_E_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Polygon, POLYGON_USDC_E_TOKEN_ID));

pub const WORLD_USDC_E_TOKEN_ID: &str = "0x79A02482A880bCE3F13e09Da970dC34db4CD24d1";
pub static WORLD_USDC_E_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::World, WORLD_USDC_E_TOKEN_ID));

pub const ZKSYNC_USDC_E_TOKEN_ID: &str = "0x3355df6D4c9C3035724Fd0e3914dE96A5a83aaf4";
pub static ZKSYNC_USDC_E_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::ZkSync, ZKSYNC_USDC_E_TOKEN_ID));

pub const SEIEVM_USDC_TOKEN_ID: &str = "0xe15fC38F6D8c56aF07bbCBe3BAf5708A2Bf42392";

pub const ALGORAND_USDC_TOKEN_ID: &str = "31566704";
pub const PLASMA_USDC_TOKEN_ID: &str = "0x2d661C89D812261039AF9764eceaAee884f5F67F";
pub const SONIC_USDC_TOKEN_ID: &str = "0x29219dd400f2Bf60E5a23d13Be72B486D4038894";
pub static SONIC_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Sonic, SONIC_USDC_TOKEN_ID));

pub const ARBITRUM_USDT_TOKEN_ID: &str = "0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9";
pub static ARBITRUM_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arbitrum, ARBITRUM_USDT_TOKEN_ID));

pub const ETHEREUM_USDT_TOKEN_ID: &str = "0xdAC17F958D2ee523a2206206994597C13D831ec7";
pub static ETHEREUM_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_USDT_TOKEN_ID));

pub const USDT0_OFT_TOKEN_ID: &str = "0x779Ded0c9e1022225f8E0630b35a9b54bE713736";
pub const MANTLE_USDT0_TOKEN_ID: &str = USDT0_OFT_TOKEN_ID;
pub static MANTLE_USDT0_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Mantle, MANTLE_USDT0_TOKEN_ID));

pub const LINEA_USDT_TOKEN_ID: &str = "0xA219439258ca9da29E9Cc4cE5596924745e12B93";
pub static LINEA_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Linea, LINEA_USDT_TOKEN_ID));

pub const OPTIMISM_USDT_TOKEN_ID: &str = "0x94b008aA00579c1307B0EF2c499aD98a8ce58e58";
pub static OPTIMISM_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Optimism, OPTIMISM_USDT_TOKEN_ID));

pub const OPTIMISM_USDT0_TOKEN_ID: &str = "0x01bFF41798a0BcF287b996046Ca68b395DbC1071";
pub static OPTIMISM_USDT0_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Optimism, OPTIMISM_USDT0_TOKEN_ID));

pub const POLYGON_USDT_TOKEN_ID: &str = "0xc2132D05D31c914a87C6611C10748AEb04B58e8F";
pub static POLYGON_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Polygon, POLYGON_USDT_TOKEN_ID));

pub const ZKSYNC_USDT_TOKEN_ID: &str = "0x493257fD37EDB34451f62EDf8D2a0C418852bA4C";
pub static ZKSYNC_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::ZkSync, ZKSYNC_USDT_TOKEN_ID));

pub const SMARTCHAIN_USDT_TOKEN_ID: &str = "0x55d398326f99059fF775485246999027B3197955";
pub static SMARTCHAIN_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::SmartChain, SMARTCHAIN_USDT_TOKEN_ID));

pub const AVALANCHE_USDT_TOKEN_ID: &str = "0x9702230A8Ea53601f5cD2dc00fDBc13d4dF4A8c7";
pub static AVALANCHE_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::AvalancheC, AVALANCHE_USDT_TOKEN_ID));

pub const CELO_USDT_TOKEN_ID: &str = "0x48065fbBE25f71C9282ddf5e1cD6D6A887483D5e";
pub static CELO_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Celo, CELO_USDT_TOKEN_ID));

pub const SOLANA_USDT_TOKEN_ID: &str = "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB";
pub static SOLANA_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_USDT_TOKEN_ID));

pub const SOLANA_PYUSD_TOKEN_ID: &str = "2b1kV6DkPAnxd5ixfnxCpjxmKwqjjaYmCZfHsFu24GXo";
pub static SOLANA_PYUSD_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_PYUSD_TOKEN_ID));

pub const TRON_USDT_TOKEN_ID: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
pub static TRON_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Tron, TRON_USDT_TOKEN_ID));
pub const TRON_WTRX_TOKEN_ID: &str = "TNUC9Qb1rRpS5CbWLmNMxXBjyFoydXjWFR";

pub const TON_USDT_TOKEN_ID: &str = "EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs";
pub static TON_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ton, TON_USDT_TOKEN_ID));

pub const TON_STON_TOKEN_ID: &str = "EQA2kCVNwVsil2EM2mB0SkXytxCqQjS4mttjDpnXmwG9T6bO";
pub static TON_STON_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ton, TON_STON_TOKEN_ID));

pub const TON_DUST_TOKEN_ID: &str = "EQBlqsm144Dq6SjbPI4jjZvA1hqTIP3CvHovbIfW_t-SCALE";
pub static TON_DUST_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ton, TON_DUST_TOKEN_ID));

pub const NEAR_USDT_TOKEN_ID: &str = "usdt.tether-token.near";
pub static NEAR_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Near, NEAR_USDT_TOKEN_ID));

pub const INK_USDT0_TOKEN_ID: &str = "0x0200C29006150606B650577BBE7B6248F58470c1";
pub static INK_USDT0_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ink, INK_USDT0_TOKEN_ID));

pub const HYPEREVM_USDT_TOKEN_ID: &str = "0xB8CE59FC3717ada4C02eaDF9682A9e934F625ebb";
pub static HYPEREVM_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Hyperliquid, HYPEREVM_USDT_TOKEN_ID));

pub const SEIEVM_USDT_TOKEN_ID: &str = "0x9151434b16b9763660705744891fA906F660EcC5";

pub const UNICHAIN_USDT0_TOKEN_ID: &str = "0x9151434b16b9763660705744891fA906F660EcC5";
pub static UNICHAIN_USDT0_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Unichain, UNICHAIN_USDT0_TOKEN_ID));

pub const PLASMA_USDT_TOKEN_ID: &str = "0xB8CE59FC3717ada4C02eaDF9682A9e934F625ebb";
pub static PLASMA_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Plasma, PLASMA_USDT_TOKEN_ID));

pub const MONAD_USDT_TOKEN_ID: &str = "0xe7cd86e13AC4309349F30B3435a9d337750fC82D";
pub static MONAD_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Monad, MONAD_USDT_TOKEN_ID));

pub const APTOS_USDT_TOKEN_ID: &str = "0x357b0b74bc833e95a115ad22604854d6b0fca151cecd94111770e5d6ffc9dc2b";
pub static APTOS_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Aptos, APTOS_USDT_TOKEN_ID));

pub const APTOS_USDC_TOKEN_ID: &str = "0xbae207659db88bea0cbead6da0ed00aac12edcdda169e591cd41c94180b46f3b";
pub static APTOS_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Aptos, APTOS_USDC_TOKEN_ID));

pub const ARBITRUM_WBTC_TOKEN_ID: &str = "0x2f2a2543B76A4166549F7aaB2e75Bef0aefC5B0f";
pub static ARBITRUM_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arbitrum, ARBITRUM_WBTC_TOKEN_ID));

pub const ETHEREUM_WBTC_TOKEN_ID: &str = "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599";
pub static ETHEREUM_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_WBTC_TOKEN_ID));

pub const LINEA_WBTC_TOKEN_ID: &str = "0x3aAB2285ddcDdaD8edf438C1bAB47e1a9D05a9b4";
pub static LINEA_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Linea, LINEA_WBTC_TOKEN_ID));

pub const OPTIMISM_WBTC_TOKEN_ID: &str = "0x68f180fcCe6836688e9084f035309E29Bf0A2095";
pub static OPTIMISM_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Optimism, OPTIMISM_WBTC_TOKEN_ID));

pub const POLYGON_WBTC_TOKEN_ID: &str = "0x1BFD67037B42Cf73acF2047067bd4F2C47D9BfD6";
pub static POLYGON_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Polygon, POLYGON_WBTC_TOKEN_ID));

pub const SONIC_WBTC_TOKEN_ID: &str = "0x0555E30da8f98308EdB960aa94C0Db47230d2B9c";

pub const WORLD_WBTC_TOKEN_ID: &str = "0x03C7054BCB39f7b2e5B2c7AcB37583e32D70Cfa3";
pub static WORLD_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::World, WORLD_WBTC_TOKEN_ID));

pub const ZKSYNC_WBTC_TOKEN_ID: &str = "0xBBeB516fb02a01611cBBE0453Fe3c580D7281011";
pub static ZKSYNC_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::ZkSync, ZKSYNC_WBTC_TOKEN_ID));

pub const ARBITRUM_WETH_TOKEN_ID: &str = "0x82aF49447D8a07e3bd95BD0d56f35241523fBab1";
pub static ARBITRUM_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arbitrum, ARBITRUM_WETH_TOKEN_ID));

pub const BLAST_WETH_TOKEN_ID: &str = "0x4300000000000000000000000000000000000004";
pub static BLAST_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Blast, BLAST_WETH_TOKEN_ID));

pub const ETHEREUM_WETH_TOKEN_ID: &str = "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2";
pub static ETHEREUM_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_WETH_TOKEN_ID));

pub const LINEA_WETH_TOKEN_ID: &str = "0xe5D7C2a44FfDDf6b295A15c148167daaAf5Cf34f";
pub static LINEA_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Linea, LINEA_WETH_TOKEN_ID));

pub const BASE_WETH_TOKEN_ID: &str = "0x4200000000000000000000000000000000000006";
pub static BASE_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Base, BASE_WETH_TOKEN_ID));

pub const OPTIMISM_WETH_TOKEN_ID: &str = "0x4200000000000000000000000000000000000006";
pub static OPTIMISM_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Optimism, OPTIMISM_WETH_TOKEN_ID));

pub const OPBNB_WETH_TOKEN_ID: &str = "0x4200000000000000000000000000000000000006";

pub const POLYGON_WETH_TOKEN_ID: &str = "0x7ceB23fD6bC0adD59E62ac25578270cFf1b9f619";
pub static POLYGON_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Polygon, POLYGON_WETH_TOKEN_ID));

pub const GNOSIS_WETH_TOKEN_ID: &str = "0x6A023CCd1ff6F2045C3309768eAd9E68F978f6e1";
pub static GNOSIS_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Gnosis, GNOSIS_WETH_TOKEN_ID));

pub const WORLD_WETH_TOKEN_ID: &str = "0x4200000000000000000000000000000000000006";
pub static WORLD_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::World, WORLD_WETH_TOKEN_ID));

pub const INK_WETH_TOKEN_ID: &str = "0x4200000000000000000000000000000000000006";
pub static INK_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ink, INK_WETH_TOKEN_ID));

pub const ZKSYNC_WETH_TOKEN_ID: &str = "0x5AEa5775959fBC2557Cc8789bC1bf90A239D9a91";
pub static ZKSYNC_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::ZkSync, ZKSYNC_WETH_TOKEN_ID));

pub const UNICHAIN_WETH_TOKEN_ID: &str = "0x4200000000000000000000000000000000000006";
pub static UNICHAIN_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Unichain, UNICHAIN_WETH_TOKEN_ID));

pub const ARC_USDC_TOKEN_ID: &str = "0x3600000000000000000000000000000000000000";
pub static ARC_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arc, ARC_USDC_TOKEN_ID));
pub const ARC_EURC_TOKEN_ID: &str = "0xbEf5f6d51CB62b58e6A8f77868681825C6fe21c1";
pub static ARC_EURC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arc, ARC_EURC_TOKEN_ID));
pub const ETHEREUM_EURC_TOKEN_ID: &str = "0x1aBaEA1f7C830bD89Acc67eC4af516284b1bC33c";
pub static ETHEREUM_EURC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_EURC_TOKEN_ID));
pub const BASE_EURC_TOKEN_ID: &str = "0x60a3E35Cc302bFA44Cb288Bc5a4F316Fdb1adb42";
pub static BASE_EURC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Base, BASE_EURC_TOKEN_ID));
pub const AVALANCHE_EURC_TOKEN_ID: &str = "0xC891EB4cbdEFf6e073e859e987815Ed1505c2ACD";
pub static AVALANCHE_EURC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::AvalancheC, AVALANCHE_EURC_TOKEN_ID));
pub const SOLANA_EURC_TOKEN_ID: &str = "HzwqbKZw8HxMN6bF2yFZNrht3c2iXXzpKcFu7uBEDKtr";
pub static SOLANA_EURC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_EURC_TOKEN_ID));
pub const ARC_CIRBTC_TOKEN_ID: &str = "0x171A4217b86A807A64eB94757Db6849fb4bDbAA0";
pub static ARC_CIRBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arc, ARC_CIRBTC_TOKEN_ID));

pub static STABLE_USDT0_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Stable, USDT0_OFT_TOKEN_ID));

pub const ROBINHOOD_WETH_TOKEN_ID: &str = "0x0Bd7D308f8E1639FAb988df18A8011f41EAcAD73";
pub static ROBINHOOD_WETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Robinhood, ROBINHOOD_WETH_TOKEN_ID));

pub const ROBINHOOD_USDG_TOKEN_ID: &str = "0x5fc5360D0400a0Fd4f2af552ADD042D716F1d168";
pub static ROBINHOOD_USDG_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Robinhood, ROBINHOOD_USDG_TOKEN_ID));
pub const SOLANA_USDG_TOKEN_ID: &str = "2u1tszSeqZ3qBWF3uNGPFc8TzMk2tdiwknnRMWGWjGWH";
pub static SOLANA_USDG_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_USDG_TOKEN_ID));

pub const CELO_WETH_TOKEN_ID: &str = "0x471EcE3750Da237f93B8E339c536989b8978a438";

pub const BASE_CBBTC_TOKEN_ID: &str = "0xcbB7C0000aB88B473b1f5aFd9ef808440eed33Bf";
pub static BASE_CBBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Base, BASE_CBBTC_TOKEN_ID));

pub const ETHEREUM_CBBTC_TOKEN_ID: &str = "0xcbB7C0000aB88B473b1f5aFd9ef808440eed33Bf";
pub static ETHEREUM_CBBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_CBBTC_TOKEN_ID));

pub const ETHEREUM_LINK_TOKEN_ID: &str = "0x514910771AF9Ca656af840dff83E8264EcF986CA";
pub static ETHEREUM_LINK_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_LINK_TOKEN_ID));

pub const ETHEREUM_UNI_TOKEN_ID: &str = "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984";
pub static ETHEREUM_UNI_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_UNI_TOKEN_ID));

pub const ETHEREUM_AAVE_TOKEN_ID: &str = "0x7Fc66500c84A76Ad7e9c93437bFc5Ac33E2DDaE9";
pub static ETHEREUM_AAVE_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_AAVE_TOKEN_ID));

pub const OPTIMISM_OP_TOKEN_ID: &str = "0x4200000000000000000000000000000000000042";
pub static OPTIMISM_OP_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Optimism, OPTIMISM_OP_TOKEN_ID));

pub const BERACHAIN_USDT_TOKEN_ID: &str = "0x779Ded0c9e1022225f8E0630b35a9b54bE713736";
pub static BERACHAIN_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Berachain, BERACHAIN_USDT_TOKEN_ID));

pub const GNOSIS_USDT_TOKEN_ID: &str = "0x4ECaBa5870353805a9F068101A40E0f32ed605C6";
pub static GNOSIS_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Gnosis, GNOSIS_USDT_TOKEN_ID));

pub const STELLAR_USDC_TOKEN_ID: &str = "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN::USDC";
pub static STELLAR_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Stellar, STELLAR_USDC_TOKEN_ID));

pub const XRP_RLUSD_TOKEN_ID: &str = "rMxCKbEDwqr76QuheSUMdEGf4B9xJ8m5De";
pub static XRP_RLUSD_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Xrp, XRP_RLUSD_TOKEN_ID));

pub const XRP_USDC_TOKEN_ID: &str = "rGm7WCVp9gb4jZHWTEtGUr4dd74z2XuWhE";
pub static XRP_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Xrp, XRP_USDC_TOKEN_ID));

pub const XLAYER_USDC_TOKEN_ID: &str = "0xB6CEceAB302E2E4948951eE7843FC24E92933061";
pub static XLAYER_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::XLayer, XLAYER_USDC_TOKEN_ID));

pub const XLAYER_USDC_E_TOKEN_ID: &str = "0x74b7F16337b8972027F6196A17a631aC6dE26d22";
pub static XLAYER_USDC_E_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::XLayer, XLAYER_USDC_E_TOKEN_ID));

pub const XLAYER_USDT_TOKEN_ID: &str = "0x779Ded0c9e1022225f8E0630b35a9b54bE713736";
pub static XLAYER_USDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::XLayer, XLAYER_USDT_TOKEN_ID));

pub const ETHEREUM_STETH_TOKEN_ID: &str = "0xae7ab96520DE3A18E5e111B5EaAb095312D7fE84";
pub static ETHEREUM_STETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_STETH_TOKEN_ID));

pub const ETHEREUM_USDS_TOKEN_ID: &str = "0xdC035D45d973E3EC169d2276DDab16f1e407384F";
pub static ETHEREUM_USDS_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_USDS_TOKEN_ID));

pub const ETHEREUM_FLIP_TOKEN_ID: &str = "0x826180541412D574cf1336d22c0C0a287822678A";

pub const BASE_USDS_TOKEN_ID: &str = "0x820C137fa70C8691f0e44Dc420a5e53c168921Dc";
pub static BASE_USDS_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Base, BASE_USDS_TOKEN_ID));

pub const BASE_WBTC_TOKEN_ID: &str = "0x0555E30da8f98308EdB960aa94C0Db47230d2B9c";
pub static BASE_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Base, BASE_WBTC_TOKEN_ID));

pub const SMARTCHAIN_WBTC_TOKEN_ID: &str = "0x0555E30da8f98308EdB960aa94C0Db47230d2B9c";
pub static SMARTCHAIN_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::SmartChain, SMARTCHAIN_WBTC_TOKEN_ID));

pub const SOLANA_USDS_TOKEN_ID: &str = "USDSwr9ApdHk5bvJKMjzff41FfuX8bSxdKcR81vTwcA";
pub static SOLANA_USDS_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_USDS_TOKEN_ID));

pub const SOLANA_WBTC_TOKEN_ID: &str = "3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh";
pub static SOLANA_WBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_WBTC_TOKEN_ID));

pub const SOLANA_CBBTC_TOKEN_ID: &str = "cbbtcf3aa214zXHbiAZQwf4122FBYbraNdFqgw4iMij";
pub static SOLANA_CBBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_CBBTC_TOKEN_ID));

pub const SOLANA_JITO_SOL_TOKEN_ID: &str = "J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn";
pub static SOLANA_JITO_SOL_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_JITO_SOL_TOKEN_ID));

pub const HYPERCORE_SPOT_HYPE_TOKEN_ID: &str = "HYPE::0x0d01dc56dcaaca66ad901c959b4011ec::150";
pub static HYPERCORE_SPOT_HYPE_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::HyperCore, HYPERCORE_SPOT_HYPE_TOKEN_ID));

pub const HYPERCORE_SPOT_USDC_TOKEN_ID: &str = "USDC::0x6d1e7cde53ba9467b783cb7c530ce054::0";
pub static HYPERCORE_SPOT_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::HyperCore, HYPERCORE_SPOT_USDC_TOKEN_ID));

pub const HYPERCORE_PERPETUAL_USDC_TOKEN_ID: &str = "perpetual::USDC";
pub static HYPERCORE_PERPETUAL_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::HyperCore, HYPERCORE_PERPETUAL_USDC_TOKEN_ID));

pub const HYPERCORE_SPOT_UBTC_TOKEN_ID: &str = "UBTC::0x8f254b963e8468305d409b33aa137c67::197";
pub static HYPERCORE_SPOT_UBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::HyperCore, HYPERCORE_SPOT_UBTC_TOKEN_ID));
pub const HYPERCORE_SPOT_UETH_TOKEN_ID: &str = "UETH::0xe1edd30daaf5caac3fe63569e24748da::221";
pub static HYPERCORE_SPOT_UETH_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::HyperCore, HYPERCORE_SPOT_UETH_TOKEN_ID));
pub const HYPERCORE_SPOT_USOL_TOKEN_ID: &str = "USOL::0x49b67c39f5566535de22b29b0e51e685::254";
pub static HYPERCORE_SPOT_USOL_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::HyperCore, HYPERCORE_SPOT_USOL_TOKEN_ID));

pub const HYPERCORE_CORE_HYPE_TOKEN_ID: &str = "HYPE:0x0d01dc56dcaaca66ad901c959b4011ec";

pub const SUI_NAVX_TOKEN_ID: &str = "0xa99b8952d4f7d947ea77fe0ecdcc9e5fc0bcab2841d6e2a5aa00c3044e5544b5::navx::NAVX";
pub static SUI_NAVX_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Sui, SUI_NAVX_TOKEN_ID));

pub const SUI_WAL_TOKEN_ID: &str = "0x356a26eb9e012a68958082340d4c4116e7f55615cf27affcff209cf0ae544f59::wal::WAL";
pub static SUI_WAL_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Sui, SUI_WAL_TOKEN_ID));

pub const SUI_XBTC_TOKEN_ID: &str = "0x876a4b7bce8aeaef60464c11f4026903e9afacab79b9b142686158aa86560b50::xbtc::XBTC";
pub static SUI_XBTC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Sui, SUI_XBTC_TOKEN_ID));

pub const SUI_SBUSDT_TOKEN_ID: &str = "0x375f70cf2ae4c00bf37117d0c85a2c71545e6ee05c4a5c7d282cd66a4504b068::usdt::USDT";
pub static SUI_SBUSDT_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Sui, SUI_SBUSDT_TOKEN_ID));

pub const THORCHAIN_TCY_TOKEN_ID: &str = "tcy";
pub static THORCHAIN_TCY_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Thorchain, THORCHAIN_TCY_TOKEN_ID));

pub const TEMPO_BRIDGED_USDC_TOKEN_ID: &str = "0x20C000000000000000000000b9537d11c60E8b50";
pub static TEMPO_BRIDGED_USDC_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Tempo, TEMPO_BRIDGED_USDC_TOKEN_ID));

pub const TEMPO_USDT0_TOKEN_ID: &str = "0x20C00000000000000000000014f22CA97301EB73";
pub static TEMPO_USDT0_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Tempo, TEMPO_USDT0_TOKEN_ID));

pub const TEMPO_PATHUSD_TOKEN_ID: &str = "0x20C0000000000000000000000000000000000000";
pub static TEMPO_PATHUSD_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Tempo, TEMPO_PATHUSD_TOKEN_ID));

pub const ARBITRUM_USDS_TOKEN_ID: &str = "0x6491c05A82219b8D1479057361ff1654749b876b";

pub const ETHEREUM_USDE_TOKEN_ID: &str = "0x4c9EDD5852cd905f086C759E8383e09bff1E68B3";
pub const USDE_OFT_TOKEN_ID: &str = "0x5d3a1Ff2b6BAb83b63cd9AD0787074081a52ef34";
pub static ETHEREUM_USDE_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_USDE_TOKEN_ID));
pub static SMARTCHAIN_USDE_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::SmartChain, USDE_OFT_TOKEN_ID));
pub static ARBITRUM_USDE_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arbitrum, USDE_OFT_TOKEN_ID));
pub static AVALANCHE_USDE_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::AvalancheC, USDE_OFT_TOKEN_ID));
pub static HYPEREVM_USDE_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Hyperliquid, USDE_OFT_TOKEN_ID));
pub const ZKSYNC_USDE_TOKEN_ID: &str = "0x39Fe7a0DACcE31Bd90418e3e659fb0b5f0B3Db0d";
pub const SOLANA_USDE_TOKEN_ID: &str = "DEkqHyPN7GMRJ5cArtQFAWefqbZb33Hyf6s5iCwjEonT";
pub const TON_USDE_TOKEN_ID: &str = "EQAIb6KmdfdDR7CN1GBqVJuP25iCnLKCvBlJ07Evuu2dzP5f";
pub const APTOS_USDE_TOKEN_ID: &str = "0xf37a8864fe737eb8ec2c2931047047cbaed1beed3fb0e5b7c5526dafd3b9c2e9";

pub const USD1_TOKEN_ID: &str = "0x8d0D000Ee44948FC98c9B98A4FA4921476f08B0d";
pub static ETHEREUM_USD1_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, USD1_TOKEN_ID));
pub const USD1_OFT_TOKEN_ID: &str = "0x111111d2bf19e43C34263401e0CAd979eD1cdb61";
pub const SOLANA_USD1_TOKEN_ID: &str = "USD1ttGY1N17NEEHLmELoaybftRBUSErhqYiQzvEmuB";
pub static SOLANA_USD1_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Solana, SOLANA_USD1_TOKEN_ID));
pub const TRON_USD1_TOKEN_ID: &str = "TPFqcBAaaUMCSVRCqPaQ9QnzKhmuoLR6Rc";
pub const APTOS_USD1_TOKEN_ID: &str = "0x05fabd1b12e39967a3c24e91b7b8f67719a6dacee74f3c8b9fb7d93e855437d2";

pub const USDG_TOKEN_ID: &str = "0xe343167631d89B6Ffc58B88d6b7fB0228795491D";
pub static ETHEREUM_USDG_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, USDG_TOKEN_ID));
pub const XLAYER_USDG_TOKEN_ID: &str = "0x4ae46a509F6b1D9056937BA4500cb143933D2dc8";
pub static XLAYER_USDG_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::XLayer, XLAYER_USDG_TOKEN_ID));
pub const ARBITRUM_USDG_TOKEN_ID: &str = "0x004B506865409877C9fA29bfb1ebA929984B9bbC";
pub static ARBITRUM_USDG_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Arbitrum, ARBITRUM_USDG_TOKEN_ID));
pub const MANTLE_USDG_TOKEN_ID: &str = "0x063C1d1ef6e9099Ce3E8e9AD5C6173d12C49C086";

pub const ETHEREUM_PYUSD_TOKEN_ID: &str = "0x6c3ea9036406852006290770BEdFcAbA0e23A0e8";
pub static ETHEREUM_PYUSD_ASSET_ID: LazyLock<AssetId> = LazyLock::new(|| AssetId::from_token(Chain::Ethereum, ETHEREUM_PYUSD_TOKEN_ID));
pub const ARBITRUM_PYUSD_TOKEN_ID: &str = "0x46850aD61C2B7d64d08c9C754F45254596696984";
pub const INK_PYUSD_TOKEN_ID: &str = "0x142cdc44890978B506e745bB3Bd11607B7f7faEf";
pub const POLYGON_PYUSD_TOKEN_ID: &str = "0x99aF3EeA856556646C98c8B9b2548Fe815240750";
pub const XLAYER_PYUSD_TOKEN_ID: &str = "0x87b4a8176B3Df6b71e26CC095edcAf4Db07506B4";
