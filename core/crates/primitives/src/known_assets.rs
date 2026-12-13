use std::{collections::HashSet, sync::LazyLock};

use crate::{Asset, AssetId, AssetScore, AssetType, Chain, asset_constants::*};

const USDT_NAME: &str = "Tether";
const USDT_SYMBOL: &str = "USDT";
const USDC_NAME: &str = "USDC";
pub const USDC_SYMBOL: &str = "USDC";
const WBTC_SYMBOL: &str = "WBTC";
const WBTC_NAME: &str = "Wrapped BTC";
const DAI_NAME: &str = "Dai Stablecoin";
const DAI_SYMBOL: &str = "DAI";
const CBBTC_NAME: &str = "Coinbase BTC";
const CBBTC_SYMBOL: &str = "cbBTC";

fn token_asset(chain: Chain, token_id: &str, name: &str, symbol: &str, decimals: u32, asset_type: AssetType) -> Asset {
    Asset::new(AssetId::from_token(chain, token_id), name.to_string(), symbol.to_string(), decimals, asset_type)
}

pub static ETHEREUM_USDT: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Ethereum, ETHEREUM_USDT_TOKEN_ID, USDT_NAME, USDT_SYMBOL, 6, AssetType::ERC20));
pub static ETHEREUM_USDC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Ethereum, ETHEREUM_USDC_TOKEN_ID, USDC_NAME, USDC_SYMBOL, 6, AssetType::ERC20));
pub static ETHEREUM_WBTC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Ethereum, ETHEREUM_WBTC_TOKEN_ID, WBTC_NAME, WBTC_SYMBOL, 8, AssetType::ERC20));
pub static ETHEREUM_DAI: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Ethereum, ETHEREUM_DAI_TOKEN_ID, DAI_NAME, DAI_SYMBOL, 18, AssetType::ERC20));
pub static ETHEREUM_CBBTC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Ethereum, ETHEREUM_CBBTC_TOKEN_ID, CBBTC_NAME, CBBTC_SYMBOL, 8, AssetType::ERC20));
pub static ETHEREUM_FLIP: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Ethereum, ETHEREUM_FLIP_TOKEN_ID, "Chainflip", "FLIP", 18, AssetType::ERC20));

pub static ARBITRUM_USDC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Arbitrum, ARBITRUM_USDC_TOKEN_ID, USDC_NAME, USDC_SYMBOL, 6, AssetType::ERC20));
pub static ARBITRUM_USDT: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Arbitrum, ARBITRUM_USDT_TOKEN_ID, USDT_NAME, USDT_SYMBOL, 6, AssetType::ERC20));

pub static BASE_USDC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Base, BASE_USDC_TOKEN_ID, USDC_NAME, USDC_SYMBOL, 6, AssetType::ERC20));

pub static POLYGON_USDC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Polygon, POLYGON_USDC_TOKEN_ID, USDC_NAME, USDC_SYMBOL, 6, AssetType::ERC20));

pub static SMARTCHAIN_USDT: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::SmartChain, SMARTCHAIN_USDT_TOKEN_ID, USDT_NAME, USDT_SYMBOL, 18, AssetType::BEP20));
pub static SMARTCHAIN_USDC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::SmartChain, SMARTCHAIN_USDC_TOKEN_ID, USDC_NAME, USDC_SYMBOL, 18, AssetType::BEP20));
pub static SMARTCHAIN_ETH: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::SmartChain, SMARTCHAIN_ETH_TOKEN_ID, "Ethereum Token", "ETH", 18, AssetType::BEP20));
pub static SMARTCHAIN_BTCB: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::SmartChain, SMARTCHAIN_BTCB_TOKEN_ID, "BTCB Token", "BTCB", 18, AssetType::BEP20));

pub static AVALANCHE_USDT: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::AvalancheC, AVALANCHE_USDT_TOKEN_ID, USDT_NAME, USDT_SYMBOL, 6, AssetType::ERC20));
pub static AVALANCHE_USDC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::AvalancheC, AVALANCHE_USDC_TOKEN_ID, USDC_NAME, USDC_SYMBOL, 6, AssetType::ERC20));

pub static HYPERCORE_HYPE: LazyLock<Asset> = LazyLock::new(|| Asset::from_chain(Chain::HyperCore));
pub static HYPERCORE_SPOT_HYPE: LazyLock<Asset> = LazyLock::new(|| Asset::new(HYPERCORE_SPOT_HYPE_ASSET_ID.clone(), "Hyperliquid".to_string(), "HYPE".to_string(), 8, AssetType::TOKEN));
pub static HYPERCORE_SPOT_USDC: LazyLock<Asset> = LazyLock::new(|| Asset::new(HYPERCORE_SPOT_USDC_ASSET_ID.clone(), USDC_NAME.to_string(), USDC_SYMBOL.to_string(), 8, AssetType::TOKEN));
pub static HYPERCORE_PERPETUAL_USDC: LazyLock<Asset> = LazyLock::new(|| Asset::new(HYPERCORE_PERPETUAL_USDC_ASSET_ID.clone(), USDC_NAME.to_string(), USDC_SYMBOL.to_string(), 6, AssetType::PERPETUAL));
pub static HYPERCORE_SPOT_UBTC: LazyLock<Asset> = LazyLock::new(|| Asset::new(HYPERCORE_SPOT_UBTC_ASSET_ID.clone(), "Bitcoin".to_string(), "UBTC".to_string(), 10, AssetType::TOKEN));
pub static HYPERCORE_SPOT_UETH: LazyLock<Asset> = LazyLock::new(|| Asset::new(HYPERCORE_SPOT_UETH_ASSET_ID.clone(), "Ethereum".to_string(), "UETH".to_string(), 9, AssetType::TOKEN));
pub static HYPERCORE_SPOT_USOL: LazyLock<Asset> = LazyLock::new(|| Asset::new(HYPERCORE_SPOT_USOL_ASSET_ID.clone(), "Solana".to_string(), "USOL".to_string(), 8, AssetType::TOKEN));

pub static HYPEREVM_HYPE: LazyLock<Asset> = LazyLock::new(|| Asset::from_chain(Chain::Hyperliquid));

pub static SOLANA_USDC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Solana, SOLANA_USDC_TOKEN_ID, USDC_NAME, USDC_SYMBOL, 6, AssetType::SPL));
pub static SOLANA_USDT: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Solana, SOLANA_USDT_TOKEN_ID, USDT_NAME, USDT_SYMBOL, 6, AssetType::SPL));

pub static THORCHAIN_TCY: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Thorchain, THORCHAIN_TCY_TOKEN_ID, "TCY", "TCY", 8, AssetType::TOKEN));

pub static TRON_USDT: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Tron, TRON_USDT_TOKEN_ID, USDT_NAME, USDT_SYMBOL, 6, AssetType::TRC20));

pub static ARC_EURC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Arc, ARC_EURC_TOKEN_ID, "EURC", "EURC", 6, AssetType::ERC20));

pub static TEMPO_BRIDGED_USDC: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Tempo, TEMPO_BRIDGED_USDC_TOKEN_ID, "Bridged USDC", "USDC.e", 6, AssetType::TIP20));
pub static TEMPO_USDT0: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Tempo, TEMPO_USDT0_TOKEN_ID, "USDT0", "USDT0", 6, AssetType::TIP20));
pub static TEMPO_PATHUSD: LazyLock<Asset> = LazyLock::new(|| token_asset(Chain::Tempo, TEMPO_PATHUSD_TOKEN_ID, "pathUSD", "pathUSD", 6, AssetType::TIP20));

pub struct WalletDefaultAsset {
    pub asset: &'static Asset,
    pub rank: i32,
}

pub static WALLET_DEFAULT_ASSETS: LazyLock<Vec<WalletDefaultAsset>> = LazyLock::new(|| {
    vec![
        WalletDefaultAsset { asset: &ARC_EURC, rank: 16 },
        WalletDefaultAsset {
            asset: &HYPERCORE_PERPETUAL_USDC,
            rank: AssetScore::default().rank,
        },
        WalletDefaultAsset { asset: &HYPERCORE_SPOT_USDC, rank: 32 },
        WalletDefaultAsset { asset: &SOLANA_USDC, rank: 34 },
        WalletDefaultAsset { asset: &SOLANA_USDT, rank: 34 },
        WalletDefaultAsset { asset: &TEMPO_BRIDGED_USDC, rank: 18 },
        WalletDefaultAsset { asset: &TEMPO_PATHUSD, rank: 16 },
        WalletDefaultAsset { asset: &TEMPO_USDT0, rank: 26 },
        WalletDefaultAsset { asset: &TRON_USDT, rank: 33 },
    ]
});

pub fn wallet_default_assets(chain: Chain) -> Vec<Asset> {
    WALLET_DEFAULT_ASSETS.iter().filter(|default| default.asset.chain() == chain).map(|default| default.asset.clone()).collect()
}

pub fn default_token_rank(asset_id: &AssetId) -> i32 {
    WALLET_DEFAULT_ASSETS
        .iter()
        .find(|default| default.asset.id == *asset_id)
        .map(|default| default.rank)
        .unwrap_or_else(|| AssetScore::default().rank)
}

fn token_ids(chains: &[Chain], token_id: &str) -> impl Iterator<Item = AssetId> {
    chains.iter().map(move |chain| AssetId::from_token(*chain, token_id))
}

pub static USDT_ASSET_IDS: LazyLock<Vec<AssetId>> = LazyLock::new(|| {
    [
        AssetId::from_token(Chain::Ethereum, ETHEREUM_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Tron, TRON_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Solana, SOLANA_USDT_TOKEN_ID),
        AssetId::from_token(Chain::AvalancheC, AVALANCHE_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Ton, TON_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Celo, CELO_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Near, NEAR_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Aptos, APTOS_USDT_TOKEN_ID),
        AssetId::from_token(Chain::SmartChain, SMARTCHAIN_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Arbitrum, ARBITRUM_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Polygon, POLYGON_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Optimism, OPTIMISM_USDT0_TOKEN_ID),
        AssetId::from_token(Chain::Unichain, UNICHAIN_USDT0_TOKEN_ID),
        AssetId::from_token(Chain::SeiEvm, SEIEVM_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Ink, INK_USDT0_TOKEN_ID),
        AssetId::from_token(Chain::Monad, MONAD_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Hyperliquid, HYPEREVM_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Plasma, PLASMA_USDT_TOKEN_ID),
        AssetId::from_token(Chain::Tempo, TEMPO_USDT0_TOKEN_ID),
    ]
    .into_iter()
    .chain(token_ids(&[Chain::Mantle, Chain::Berachain, Chain::XLayer, Chain::Stable], USDT0_OFT_TOKEN_ID))
    .collect()
});

pub static USDC_ASSET_IDS: LazyLock<Vec<AssetId>> = LazyLock::new(|| {
    vec![
        AssetId::from_token(Chain::Ethereum, ETHEREUM_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Arbitrum, ARBITRUM_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Base, BASE_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Optimism, OPTIMISM_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Polygon, POLYGON_USDC_TOKEN_ID),
        AssetId::from_token(Chain::AvalancheC, AVALANCHE_USDC_TOKEN_ID),
        AssetId::from_token(Chain::SmartChain, SMARTCHAIN_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Unichain, UNICHAIN_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Monad, MONAD_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Hyperliquid, HYPEREVM_USDC_TOKEN_ID),
        HYPERCORE_SPOT_USDC_ASSET_ID.clone(),
        HYPERCORE_PERPETUAL_USDC_ASSET_ID.clone(),
        AssetId::from_token(Chain::Solana, SOLANA_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Sui, SUI_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Celo, CELO_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Ink, INK_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Near, NEAR_USDC_TOKEN_ID),
        AssetId::from_token(Chain::ZkSync, ZKSYNC_USDC_TOKEN_ID),
        AssetId::from_token(Chain::World, WORLD_USDC_E_TOKEN_ID),
        AssetId::from_token(Chain::SeiEvm, SEIEVM_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Plasma, PLASMA_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Sonic, SONIC_USDC_TOKEN_ID),
        AssetId::from_token(Chain::XLayer, XLAYER_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Aptos, APTOS_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Algorand, ALGORAND_USDC_TOKEN_ID),
        AssetId::from_token(Chain::Stellar, STELLAR_USDC_TOKEN_ID),
        AssetId::from_chain(Chain::Arc),
        AssetId::from_token(Chain::Arc, ARC_USDC_TOKEN_ID),
    ]
});

pub static USDS_ASSET_IDS: LazyLock<Vec<AssetId>> = LazyLock::new(|| {
    vec![
        ETHEREUM_USDS_ASSET_ID.clone(),
        AssetId::from_token(Chain::Arbitrum, ARBITRUM_USDS_TOKEN_ID),
        BASE_USDS_ASSET_ID.clone(),
        SOLANA_USDS_ASSET_ID.clone(),
    ]
});

pub static USDE_ASSET_IDS: LazyLock<Vec<AssetId>> = LazyLock::new(|| {
    [
        AssetId::from_token(Chain::Ethereum, ETHEREUM_USDE_TOKEN_ID),
        AssetId::from_token(Chain::ZkSync, ZKSYNC_USDE_TOKEN_ID),
        AssetId::from_token(Chain::Solana, SOLANA_USDE_TOKEN_ID),
        AssetId::from_token(Chain::Ton, TON_USDE_TOKEN_ID),
        AssetId::from_token(Chain::Aptos, APTOS_USDE_TOKEN_ID),
    ]
    .into_iter()
    .chain(token_ids(
        &[
            Chain::SmartChain,
            Chain::Arbitrum,
            Chain::AvalancheC,
            Chain::Base,
            Chain::Berachain,
            Chain::Blast,
            Chain::Hyperliquid,
            Chain::Linea,
            Chain::Manta,
            Chain::Mantle,
            Chain::Monad,
            Chain::Optimism,
            Chain::Plasma,
            Chain::Robinhood,
            Chain::XLayer,
        ],
        USDE_OFT_TOKEN_ID,
    ))
    .collect()
});

pub static USD1_ASSET_IDS: LazyLock<Vec<AssetId>> = LazyLock::new(|| {
    [
        AssetId::from_token(Chain::Solana, SOLANA_USD1_TOKEN_ID),
        AssetId::from_token(Chain::Tron, TRON_USD1_TOKEN_ID),
        AssetId::from_token(Chain::Aptos, APTOS_USD1_TOKEN_ID),
    ]
    .into_iter()
    .chain(token_ids(&[Chain::Ethereum, Chain::SmartChain], USD1_TOKEN_ID))
    .chain(token_ids(&[Chain::Mantle, Chain::Monad], USD1_OFT_TOKEN_ID))
    .collect()
});

pub static USDG_ASSET_IDS: LazyLock<Vec<AssetId>> = LazyLock::new(|| {
    [
        ROBINHOOD_USDG_ASSET_ID.clone(),
        SOLANA_USDG_ASSET_ID.clone(),
        AssetId::from_token(Chain::XLayer, XLAYER_USDG_TOKEN_ID),
        AssetId::from_token(Chain::Arbitrum, ARBITRUM_USDG_TOKEN_ID),
        AssetId::from_token(Chain::Mantle, MANTLE_USDG_TOKEN_ID),
    ]
    .into_iter()
    .chain(token_ids(&[Chain::Ethereum, Chain::Ink], USDG_TOKEN_ID))
    .collect()
});

pub static PYUSD_ASSET_IDS: LazyLock<Vec<AssetId>> = LazyLock::new(|| {
    vec![
        AssetId::from_token(Chain::Ethereum, ETHEREUM_PYUSD_TOKEN_ID),
        AssetId::from_token(Chain::Arbitrum, ARBITRUM_PYUSD_TOKEN_ID),
        AssetId::from_token(Chain::Ink, INK_PYUSD_TOKEN_ID),
        AssetId::from_token(Chain::Polygon, POLYGON_PYUSD_TOKEN_ID),
        AssetId::from_token(Chain::XLayer, XLAYER_PYUSD_TOKEN_ID),
        AssetId::from_token(Chain::Solana, SOLANA_PYUSD_TOKEN_ID),
    ]
});

pub static STABLECOIN_ASSET_IDS: LazyLock<HashSet<AssetId>> = LazyLock::new(|| {
    [&USDT_ASSET_IDS, &USDC_ASSET_IDS, &USDS_ASSET_IDS, &USDE_ASSET_IDS, &USD1_ASSET_IDS, &USDG_ASSET_IDS, &PYUSD_ASSET_IDS]
        .into_iter()
        .flat_map(|ids| ids.iter().cloned())
        .collect()
});

pub fn hypercore_spot_asset_id(contract: &str) -> Option<AssetId> {
    [&HYPERCORE_SPOT_HYPE, &HYPERCORE_SPOT_USDC, &HYPERCORE_SPOT_UBTC, &HYPERCORE_SPOT_UETH, &HYPERCORE_SPOT_USOL]
        .into_iter()
        .map(|asset| &asset.id)
        .find(|asset_id| asset_id.contract().as_deref() == Some(contract))
        .cloned()
}
