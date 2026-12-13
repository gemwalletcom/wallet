use crate::{SwapperError, SwapperQuoteAsset, models::SwapperChainAsset};
use primitives::{
    AssetId, Chain,
    asset_constants::{
        APTOS_USDC_ASSET_ID, APTOS_USDT_ASSET_ID, ARBITRUM_ARB_ASSET_ID, ARBITRUM_USDC_ASSET_ID, ARBITRUM_USDT_ASSET_ID, ARBITRUM_WETH_ASSET_ID, AVALANCHE_USDC_ASSET_ID, AVALANCHE_USDT_ASSET_ID, BASE_CBBTC_ASSET_ID, BASE_USDC_ASSET_ID,
        BASE_WETH_ASSET_ID, BERACHAIN_USDT_ASSET_ID, ETHEREUM_AAVE_ASSET_ID, ETHEREUM_CBBTC_ASSET_ID, ETHEREUM_DAI_ASSET_ID, ETHEREUM_LINK_ASSET_ID, ETHEREUM_UNI_ASSET_ID, ETHEREUM_USD1_ASSET_ID, ETHEREUM_USDC_ASSET_ID,
        ETHEREUM_USDT_ASSET_ID, ETHEREUM_WBTC_ASSET_ID, ETHEREUM_WETH_ASSET_ID, ETHEREUM_WSTETH_ASSET_ID, ETHEREUM_XAUT_ASSET_ID, GNOSIS_USDC_ASSET_ID, GNOSIS_USDT_ASSET_ID, GNOSIS_WETH_ASSET_ID, HYPERCORE_SPOT_USDC_ASSET_ID,
        MONAD_USDC_ASSET_ID, MONAD_USDT_ASSET_ID, NEAR_USDC_ASSET_ID, NEAR_USDT_ASSET_ID, OPTIMISM_OP_ASSET_ID, OPTIMISM_USDC_ASSET_ID, OPTIMISM_USDT_ASSET_ID, OPTIMISM_USDT0_ASSET_ID, OPTIMISM_WETH_ASSET_ID, PLASMA_USDT_ASSET_ID,
        POLYGON_USDC_ASSET_ID, POLYGON_USDT_ASSET_ID, POLYGON_WETH_ASSET_ID, ROBINHOOD_USDG_ASSET_ID, ROBINHOOD_WETH_ASSET_ID, SMARTCHAIN_USDC_ASSET_ID, SMARTCHAIN_USDT_ASSET_ID, SOLANA_USD1_ASSET_ID, SOLANA_USDC_ASSET_ID,
        SOLANA_USDT_ASSET_ID, STELLAR_USDC_ASSET_ID, SUI_USDC_ASSET_ID, TON_USDT_ASSET_ID, TRON_USDT_ASSET_ID, XLAYER_USDC_E_ASSET_ID, XLAYER_USDT_ASSET_ID,
    },
};
use std::{collections::HashMap, sync::LazyLock};

pub const NEAR_INTENTS_WRAP_NEAR: &str = "nep141:wrap.near";
pub const NEAR_INTENTS_NEAR_USDC: &str = "nep141:17208628f84f5d6ad33f0da3bbbeb27ffcb398eac501a31bd6ad2011e36133a1";
pub const NEAR_INTENTS_NEAR_USDT: &str = "nep141:usdt.tether-token.near";
pub const NEAR_INTENTS_ETH_NATIVE: &str = "nep141:eth.omft.near";
pub const NEAR_INTENTS_ETH_USDC: &str = "nep141:eth-0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48.omft.near";
pub const NEAR_INTENTS_ETH_USDT: &str = "nep141:eth-0xdac17f958d2ee523a2206206994597c13d831ec7.omft.near";
pub const NEAR_INTENTS_ETH_WBTC: &str = "nep141:eth-0x2260fac5e5542a773aa44fbcfedf7c193bc2c599.omft.near";
pub const NEAR_INTENTS_ETH_WETH: &str = "nep141:eth-0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2.omft.near";
pub const NEAR_INTENTS_ETH_XAUT: &str = "nep141:eth-0x68749665ff8d2d112fa859aa293f07a622782f38.omft.near";
pub const NEAR_INTENTS_ETH_DAI: &str = "nep141:eth-0x6b175474e89094c44da98b954eedeac495271d0f.omft.near";
pub const NEAR_INTENTS_ETH_CBBTC: &str = "nep141:eth-0xcbb7c0000ab88b473b1f5afd9ef808440eed33bf.omft.near";
pub const NEAR_INTENTS_ETH_LINK: &str = "nep141:eth-0x514910771af9ca656af840dff83e8264ecf986ca.omft.near";
pub const NEAR_INTENTS_ETH_UNI: &str = "nep141:eth-0x1f9840a85d5af5bf1d1762f925bdaddc4201f984.omft.near";
pub const NEAR_INTENTS_ETH_AAVE: &str = "nep141:eth-0x7fc66500c84a76ad7e9c93437bfc5ac33e2ddae9.omft.near";
pub const NEAR_INTENTS_ETH_WSTETH: &str = "nep141:eth-0x7f39c581f595b53c5cb19bd0b3f8da6c935e2ca0.omft.near";
pub const NEAR_INTENTS_ETH_USD1: &str = "nep141:eth-0x8d0d000ee44948fc98c9b98a4fa4921476f08b0d.omft.near";
pub const NEAR_INTENTS_BTC_NATIVE: &str = "1cs_v1:btc:native:coin";
pub const NEAR_INTENTS_SOL_NATIVE: &str = "nep141:sol.omft.near";
pub const NEAR_INTENTS_SOL_USDC: &str = "nep141:sol-5ce3bf3a31af18be40ba30f721101b4341690186.omft.near";
pub const NEAR_INTENTS_SOL_USDT: &str = "nep141:sol-c800a4bd850783ccb82c2b2c7e84175443606352.omft.near";
pub const NEAR_INTENTS_SOL_USD1: &str = "nep141:sol-0x936420c6ae310eb29511d139991654f922456fbe.omdep.near";
pub const NEAR_INTENTS_SUI_NATIVE: &str = "nep141:sui.omft.near";
pub const NEAR_INTENTS_SUI_USDC: &str = "nep141:sui-c1b81ecaf27933252d31a963bc5e9458f13c18ce.omft.near";
pub const NEAR_INTENTS_ARB_NATIVE: &str = "nep141:arb.omft.near";
pub const NEAR_INTENTS_ARB_USDC: &str = "nep141:arb-0xaf88d065e77c8cc2239327c5edb3a432268e5831.omft.near";
pub const NEAR_INTENTS_ARB_USDT: &str = "nep141:arb-0xfd086bc7cd5c481dcc9c85ebe478a1c0b69fcbb9.omft.near";
pub const NEAR_INTENTS_ARB_ARB: &str = "nep141:arb-0x912ce59144191c1204e64559fe8253a0e49e6548.omft.near";
pub const NEAR_INTENTS_ARB_WETH: &str = "nep141:arb-0x82af49447d8a07e3bd95bd0d56f35241523fbab1.omft.near";
pub const NEAR_INTENTS_BASE_NATIVE: &str = "nep141:base.omft.near";
pub const NEAR_INTENTS_BASE_USDC: &str = "nep141:base-0x833589fcd6edb6e08f4c7c32d4f71b54bda02913.omft.near";
pub const NEAR_INTENTS_BASE_CBBTC: &str = "nep141:base-0xcbb7c0000ab88b473b1f5afd9ef808440eed33bf.omft.near";
pub const NEAR_INTENTS_BASE_WETH: &str = "nep141:base-0x4200000000000000000000000000000000000006.omft.near";
pub const NEAR_INTENTS_OPT_NATIVE: &str = "nep245:v2_1.omni.hot.tg:10_11111111111111111111";
pub const NEAR_INTENTS_OPT_USDC: &str = "nep245:v2_1.omni.hot.tg:10_A2ewyUyDp6qsue1jqZsGypkCxRJ";
pub const NEAR_INTENTS_OPT_USDT: &str = "nep245:v2_1.omni.hot.tg:10_359RPSJVdTxwTJT9TyGssr2rFoWo";
pub const NEAR_INTENTS_OPT_OP: &str = "nep245:v2_1.omni.hot.tg:10_vLAiSt9KfUGKpw5cD3vsSyNYBo7";
pub const NEAR_INTENTS_OPT_WETH: &str = "nep245:v2_1.omni.hot.tg:10_vLAiSt9KfUGKpw5cD3vsSyNYBn5";
pub const NEAR_INTENTS_OPT_USDT0: &str = "nep245:v2_1.omni.hot.tg:10_2R1RXDBxCyJTeMEsdXydh7xsHmz";
pub const NEAR_INTENTS_AVAX_NATIVE: &str = "nep141:avax.omdep.near";
pub const NEAR_INTENTS_AVAX_USDC: &str = "nep141:avax-0xb97ef9ef8734c71904d8002f8b6bc66dd9c48a6e.omdep.near";
pub const NEAR_INTENTS_AVAX_USDT: &str = "nep141:avax-0x9702230a8ea53601f5cd2dc00fdbc13d4df4a8c7.omdep.near";
pub const NEAR_INTENTS_BSC_NATIVE: &str = "nep141:bnb.omdep.near";
pub const NEAR_INTENTS_BSC_USDC: &str = "nep141:bnb-0x8ac76a51cc950d9822d68b83fe1ad97b32cd580d.omdep.near";
pub const NEAR_INTENTS_BSC_USDT: &str = "nep141:bnb-0x55d398326f99059ff775485246999027b3197955.omdep.near";
pub const NEAR_INTENTS_POL_NATIVE: &str = "nep141:pol.omdep.near";
pub const NEAR_INTENTS_POL_USDC: &str = "nep141:pol-0x3c499c542cef5e3811e1192ce70d8cc03d5c3359.omdep.near";
pub const NEAR_INTENTS_POL_USDT: &str = "nep141:pol-0xc2132d05d31c914a87c6611c10748aeb04b58e8f.omdep.near";
pub const NEAR_INTENTS_POL_WETH: &str = "nep141:pol-0x7ceb23fd6bc0add59e62ac25578270cff1b9f619.omdep.near";
pub const NEAR_INTENTS_TON_NATIVE: &str = "nep245:v2_1.omni.hot.tg:1117_";
pub const NEAR_INTENTS_TON_USDT: &str = "nep245:v2_1.omni.hot.tg:1117_3tsdfyziyc7EJbP2aULWSKU4toBaAcN4FdTgfm5W1mC4ouR";
pub const NEAR_INTENTS_TRON_NATIVE: &str = "nep141:tron.omft.near";
pub const NEAR_INTENTS_TRON_USDT: &str = "nep141:tron-d28a265909efecdcee7c5028585214ea0b96f015.omft.near";
pub const NEAR_INTENTS_DOGE_NATIVE: &str = "nep141:doge.omft.near";
pub const NEAR_INTENTS_DASH_NATIVE: &str = "nep141:dash.omft.near";
pub const NEAR_INTENTS_XRP_NATIVE: &str = "nep141:xrp.omft.near";
pub const NEAR_INTENTS_CARDANO_NATIVE: &str = "nep141:cardano.omft.near";
pub const NEAR_INTENTS_BERA_NATIVE: &str = "nep141:bera.omft.near";
pub const NEAR_INTENTS_GNOSIS_NATIVE: &str = "nep141:gnosis.omft.near";
pub const NEAR_INTENTS_GNOSIS_USDC: &str = "nep141:gnosis-0x2a22f9c3b484c3629090feed35f17ff8f88f76f0.omft.near";
pub const NEAR_INTENTS_GNOSIS_WETH: &str = "nep141:gnosis-0x6a023ccd1ff6f2045c3309768ead9e68f978f6e1.omft.near";
pub const NEAR_INTENTS_APT_NATIVE: &str = "nep141:aptos.omft.near";
pub const NEAR_INTENTS_APT_USDT: &str = "nep141:aptos-88cb7619440a914fe6400149a12b443c3ac21d59.omft.near";
pub const NEAR_INTENTS_APT_USDC: &str = "nep141:aptos-34ee497f210c5a511e8d5b53bc56d75b63612bb5.omft.near";
pub const NEAR_INTENTS_ZEC_NATIVE: &str = "nep141:zec.omft.near";
pub const NEAR_INTENTS_STELLAR_NATIVE: &str = "nep245:v2_1.omni.hot.tg:1100_111bzQBB5v7AhLyPMDwS8uJgQV24KaAPXtwyVWu2KXbbfQU6NXRCz";
pub const NEAR_INTENTS_STELLAR_USDC: &str = "nep245:v2_1.omni.hot.tg:1100_111bzQBB65GxAPAVoxqmMcgYo5oS3txhqs1Uh1cgahKQUeTUq1TJu";
pub const NEAR_INTENTS_LTC_NATIVE: &str = "nep141:ltc.omft.near";
pub const NEAR_INTENTS_BCH_NATIVE: &str = "nep141:bch.omft.near";
pub const NEAR_INTENTS_BERA_USDT: &str = "nep141:bera-0x779ded0c9e1022225f8e0630b35a9b54be713736.omft.near";
pub const NEAR_INTENTS_GNOSIS_USDT: &str = "nep141:gnosis-0x4ecaba5870353805a9f068101a40e0f32ed605c6.omft.near";
pub const NEAR_INTENTS_MONAD_NATIVE: &str = "nep245:v2_1.omni.hot.tg:143_11111111111111111111";
pub const NEAR_INTENTS_MONAD_USDT: &str = "nep245:v2_1.omni.hot.tg:143_4EJiJxSALvGoTZbnc8K7Ft9533et";
pub const NEAR_INTENTS_MONAD_USDC: &str = "nep245:v2_1.omni.hot.tg:143_2dmLwYWkCQKyTjeUPAsGJuiVLbFx";
pub const NEAR_INTENTS_XLAYER_NATIVE: &str = "nep245:v2_1.omni.hot.tg:196_11111111111111111111";
pub const NEAR_INTENTS_XLAYER_USDT: &str = "nep245:v2_1.omni.hot.tg:196_2fezDCvVYRsG8wrK6deJ2VRPiAS1";
pub const NEAR_INTENTS_XLAYER_USDC: &str = "nep245:v2_1.omni.hot.tg:196_2dK9kLNR7Ekq7su8FxNGiUW3djTw";
pub const NEAR_INTENTS_PLASMA_NATIVE: &str = "nep141:plasma.omft.near";
pub const NEAR_INTENTS_PLASMA_USDT: &str = "nep141:plasma-0xb8ce59fc3717ada4c02eadf9682a9e934f625ebb.omft.near";
pub const NEAR_INTENTS_ABSTRACT_NATIVE: &str = "nep141:abs.omdep.near";
pub const NEAR_INTENTS_HOOD_NATIVE: &str = "nep141:hood.omft.near";
pub const NEAR_INTENTS_HOOD_USDG: &str = "nep141:hood-0x5fc5360d0400a0fd4f2af552add042d716f1d168.omft.near";
pub const NEAR_INTENTS_HOOD_WETH: &str = "nep141:hood-0x0bd7d308f8e1639fab988df18a8011f41eacad73.omft.near";
pub const NEAR_INTENTS_HYPERCORE_USDC: &str = "1cs_v1:hypercore:hip1:0x6d1e7cde53ba9467b783cb7c530ce054";

type AssetsMap = HashMap<AssetId, &'static str>;

pub static NEAR_INTENTS_ASSETS: LazyLock<HashMap<Chain, AssetsMap>> = LazyLock::new(|| {
    let mut map: HashMap<Chain, AssetsMap> = HashMap::new();

    map.insert(
        Chain::Near,
        HashMap::from([
            (Chain::Near.as_asset_id(), NEAR_INTENTS_WRAP_NEAR),
            (NEAR_USDT_ASSET_ID.clone(), NEAR_INTENTS_NEAR_USDT),
            (NEAR_USDC_ASSET_ID.clone(), NEAR_INTENTS_NEAR_USDC),
        ]),
    );

    map.insert(
        Chain::Ethereum,
        HashMap::from([
            (Chain::Ethereum.as_asset_id(), NEAR_INTENTS_ETH_NATIVE),
            (ETHEREUM_USDC_ASSET_ID.clone(), NEAR_INTENTS_ETH_USDC),
            (ETHEREUM_USDT_ASSET_ID.clone(), NEAR_INTENTS_ETH_USDT),
            (ETHEREUM_WBTC_ASSET_ID.clone(), NEAR_INTENTS_ETH_WBTC),
            (ETHEREUM_WETH_ASSET_ID.clone(), NEAR_INTENTS_ETH_WETH),
            (ETHEREUM_DAI_ASSET_ID.clone(), NEAR_INTENTS_ETH_DAI),
            (ETHEREUM_CBBTC_ASSET_ID.clone(), NEAR_INTENTS_ETH_CBBTC),
            (ETHEREUM_LINK_ASSET_ID.clone(), NEAR_INTENTS_ETH_LINK),
            (ETHEREUM_UNI_ASSET_ID.clone(), NEAR_INTENTS_ETH_UNI),
            (ETHEREUM_AAVE_ASSET_ID.clone(), NEAR_INTENTS_ETH_AAVE),
            (ETHEREUM_WSTETH_ASSET_ID.clone(), NEAR_INTENTS_ETH_WSTETH),
            (ETHEREUM_XAUT_ASSET_ID.clone(), NEAR_INTENTS_ETH_XAUT),
            (ETHEREUM_USD1_ASSET_ID.clone(), NEAR_INTENTS_ETH_USD1),
        ]),
    );

    map.insert(Chain::Bitcoin, HashMap::from([(Chain::Bitcoin.as_asset_id(), NEAR_INTENTS_BTC_NATIVE)]));

    map.insert(
        Chain::Solana,
        HashMap::from([
            (Chain::Solana.as_asset_id(), NEAR_INTENTS_SOL_NATIVE),
            (SOLANA_USDC_ASSET_ID.clone(), NEAR_INTENTS_SOL_USDC),
            (SOLANA_USDT_ASSET_ID.clone(), NEAR_INTENTS_SOL_USDT),
            (SOLANA_USD1_ASSET_ID.clone(), NEAR_INTENTS_SOL_USD1),
        ]),
    );

    map.insert(Chain::Sui, HashMap::from([(Chain::Sui.as_asset_id(), NEAR_INTENTS_SUI_NATIVE), (SUI_USDC_ASSET_ID.clone(), NEAR_INTENTS_SUI_USDC)]));

    map.insert(
        Chain::Arbitrum,
        HashMap::from([
            (Chain::Arbitrum.as_asset_id(), NEAR_INTENTS_ARB_NATIVE),
            (ARBITRUM_USDC_ASSET_ID.clone(), NEAR_INTENTS_ARB_USDC),
            (ARBITRUM_USDT_ASSET_ID.clone(), NEAR_INTENTS_ARB_USDT),
            (ARBITRUM_ARB_ASSET_ID.clone(), NEAR_INTENTS_ARB_ARB),
            (ARBITRUM_WETH_ASSET_ID.clone(), NEAR_INTENTS_ARB_WETH),
        ]),
    );

    map.insert(
        Chain::Base,
        HashMap::from([
            (Chain::Base.as_asset_id(), NEAR_INTENTS_BASE_NATIVE),
            (BASE_USDC_ASSET_ID.clone(), NEAR_INTENTS_BASE_USDC),
            (BASE_CBBTC_ASSET_ID.clone(), NEAR_INTENTS_BASE_CBBTC),
            (BASE_WETH_ASSET_ID.clone(), NEAR_INTENTS_BASE_WETH),
        ]),
    );

    map.insert(
        Chain::Optimism,
        HashMap::from([
            (Chain::Optimism.as_asset_id(), NEAR_INTENTS_OPT_NATIVE),
            (OPTIMISM_USDC_ASSET_ID.clone(), NEAR_INTENTS_OPT_USDC),
            (OPTIMISM_USDT_ASSET_ID.clone(), NEAR_INTENTS_OPT_USDT),
            (OPTIMISM_OP_ASSET_ID.clone(), NEAR_INTENTS_OPT_OP),
            (OPTIMISM_WETH_ASSET_ID.clone(), NEAR_INTENTS_OPT_WETH),
            (OPTIMISM_USDT0_ASSET_ID.clone(), NEAR_INTENTS_OPT_USDT0),
        ]),
    );

    map.insert(
        Chain::AvalancheC,
        HashMap::from([
            (Chain::AvalancheC.as_asset_id(), NEAR_INTENTS_AVAX_NATIVE),
            (AVALANCHE_USDC_ASSET_ID.clone(), NEAR_INTENTS_AVAX_USDC),
            (AVALANCHE_USDT_ASSET_ID.clone(), NEAR_INTENTS_AVAX_USDT),
        ]),
    );

    map.insert(
        Chain::SmartChain,
        HashMap::from([
            (Chain::SmartChain.as_asset_id(), NEAR_INTENTS_BSC_NATIVE),
            (SMARTCHAIN_USDC_ASSET_ID.clone(), NEAR_INTENTS_BSC_USDC),
            (SMARTCHAIN_USDT_ASSET_ID.clone(), NEAR_INTENTS_BSC_USDT),
        ]),
    );

    map.insert(
        Chain::Polygon,
        HashMap::from([
            (Chain::Polygon.as_asset_id(), NEAR_INTENTS_POL_NATIVE),
            (POLYGON_USDC_ASSET_ID.clone(), NEAR_INTENTS_POL_USDC),
            (POLYGON_USDT_ASSET_ID.clone(), NEAR_INTENTS_POL_USDT),
            (POLYGON_WETH_ASSET_ID.clone(), NEAR_INTENTS_POL_WETH),
        ]),
    );

    map.insert(Chain::Ton, HashMap::from([(Chain::Ton.as_asset_id(), NEAR_INTENTS_TON_NATIVE), (TON_USDT_ASSET_ID.clone(), NEAR_INTENTS_TON_USDT)]));

    map.insert(Chain::Tron, HashMap::from([(Chain::Tron.as_asset_id(), NEAR_INTENTS_TRON_NATIVE), (TRON_USDT_ASSET_ID.clone(), NEAR_INTENTS_TRON_USDT)]));

    map.insert(Chain::Doge, HashMap::from([(Chain::Doge.as_asset_id(), NEAR_INTENTS_DOGE_NATIVE)]));
    map.insert(Chain::Dash, HashMap::from([(Chain::Dash.as_asset_id(), NEAR_INTENTS_DASH_NATIVE)]));
    map.insert(Chain::Xrp, HashMap::from([(Chain::Xrp.as_asset_id(), NEAR_INTENTS_XRP_NATIVE)]));
    map.insert(Chain::Cardano, HashMap::from([(Chain::Cardano.as_asset_id(), NEAR_INTENTS_CARDANO_NATIVE)]));
    map.insert(
        Chain::Berachain,
        HashMap::from([(Chain::Berachain.as_asset_id(), NEAR_INTENTS_BERA_NATIVE), (BERACHAIN_USDT_ASSET_ID.clone(), NEAR_INTENTS_BERA_USDT)]),
    );
    map.insert(
        Chain::Aptos,
        HashMap::from([
            (Chain::Aptos.as_asset_id(), NEAR_INTENTS_APT_NATIVE),
            (APTOS_USDT_ASSET_ID.clone(), NEAR_INTENTS_APT_USDT),
            (APTOS_USDC_ASSET_ID.clone(), NEAR_INTENTS_APT_USDC),
        ]),
    );
    map.insert(Chain::Zcash, HashMap::from([(Chain::Zcash.as_asset_id(), NEAR_INTENTS_ZEC_NATIVE)]));

    map.insert(
        Chain::Gnosis,
        HashMap::from([
            (Chain::Gnosis.as_asset_id(), NEAR_INTENTS_GNOSIS_NATIVE),
            (GNOSIS_USDC_ASSET_ID.clone(), NEAR_INTENTS_GNOSIS_USDC),
            (GNOSIS_USDT_ASSET_ID.clone(), NEAR_INTENTS_GNOSIS_USDT),
            (GNOSIS_WETH_ASSET_ID.clone(), NEAR_INTENTS_GNOSIS_WETH),
        ]),
    );

    map.insert(
        Chain::Stellar,
        HashMap::from([(Chain::Stellar.as_asset_id(), NEAR_INTENTS_STELLAR_NATIVE), (STELLAR_USDC_ASSET_ID.clone(), NEAR_INTENTS_STELLAR_USDC)]),
    );

    map.insert(Chain::Litecoin, HashMap::from([(Chain::Litecoin.as_asset_id(), NEAR_INTENTS_LTC_NATIVE)]));
    map.insert(Chain::BitcoinCash, HashMap::from([(Chain::BitcoinCash.as_asset_id(), NEAR_INTENTS_BCH_NATIVE)]));

    map.insert(
        Chain::Monad,
        HashMap::from([
            (Chain::Monad.as_asset_id(), NEAR_INTENTS_MONAD_NATIVE),
            (MONAD_USDT_ASSET_ID.clone(), NEAR_INTENTS_MONAD_USDT),
            (MONAD_USDC_ASSET_ID.clone(), NEAR_INTENTS_MONAD_USDC),
        ]),
    );

    map.insert(
        Chain::XLayer,
        HashMap::from([
            (Chain::XLayer.as_asset_id(), NEAR_INTENTS_XLAYER_NATIVE),
            (XLAYER_USDT_ASSET_ID.clone(), NEAR_INTENTS_XLAYER_USDT),
            (XLAYER_USDC_E_ASSET_ID.clone(), NEAR_INTENTS_XLAYER_USDC),
        ]),
    );

    map.insert(
        Chain::Plasma,
        HashMap::from([(Chain::Plasma.as_asset_id(), NEAR_INTENTS_PLASMA_NATIVE), (PLASMA_USDT_ASSET_ID.clone(), NEAR_INTENTS_PLASMA_USDT)]),
    );

    map.insert(Chain::Abstract, HashMap::from([(Chain::Abstract.as_asset_id(), NEAR_INTENTS_ABSTRACT_NATIVE)]));

    map.insert(
        Chain::Robinhood,
        HashMap::from([
            (Chain::Robinhood.as_asset_id(), NEAR_INTENTS_HOOD_NATIVE),
            (ROBINHOOD_USDG_ASSET_ID.clone(), NEAR_INTENTS_HOOD_USDG),
            (ROBINHOOD_WETH_ASSET_ID.clone(), NEAR_INTENTS_HOOD_WETH),
        ]),
    );

    map.insert(Chain::HyperCore, HashMap::from([(HYPERCORE_SPOT_USDC_ASSET_ID.clone(), NEAR_INTENTS_HYPERCORE_USDC)]));

    map
});

pub fn get_near_asset_id(asset: &SwapperQuoteAsset) -> Result<String, SwapperError> {
    let asset_id = asset.asset_id();
    let chain_assets = NEAR_INTENTS_ASSETS.get(&asset_id.chain).ok_or(SwapperError::NotSupportedChain)?;

    chain_assets.get(&asset_id).map(|value| (*value).to_string()).ok_or(SwapperError::NotSupportedAsset)
}

static NEAR_INTENTS_PREVIOUS_ASSETS: LazyLock<HashMap<&'static str, AssetId>> = LazyLock::new(|| {
    HashMap::from([
        ("nep141:btc.omft.near", Chain::Bitcoin.as_asset_id()),
        ("nep245:v2_1.omni.hot.tg:9745_11111111111111111111", Chain::Plasma.as_asset_id()),
        ("nep245:v2_1.omni.hot.tg:43114_11111111111111111111", Chain::AvalancheC.as_asset_id()),
        ("nep245:v2_1.omni.hot.tg:43114_3atVJH3r5c4GqiSYmg9fECvjc47o", AVALANCHE_USDC_ASSET_ID.clone()),
        ("nep245:v2_1.omni.hot.tg:43114_372BeH7ENZieCaabwkbWkBiTTgXp", AVALANCHE_USDT_ASSET_ID.clone()),
        ("nep245:v2_1.omni.hot.tg:56_11111111111111111111", Chain::SmartChain.as_asset_id()),
        ("nep245:v2_1.omni.hot.tg:56_2w93GqMcEmQFDru84j3HZZWt557r", SMARTCHAIN_USDC_ASSET_ID.clone()),
        ("nep245:v2_1.omni.hot.tg:56_2CMMyVTGZkeyNZTSvS5sarzfir6g", SMARTCHAIN_USDT_ASSET_ID.clone()),
        ("nep245:v2_1.omni.hot.tg:137_11111111111111111111", Chain::Polygon.as_asset_id()),
        ("nep245:v2_1.omni.hot.tg:137_qiStmoQJDQPTebaPjgx5VBxZv6L", POLYGON_USDC_ASSET_ID.clone()),
        ("nep245:v2_1.omni.hot.tg:137_3hpYoaLtt8MP1Z2GH1U473DMRKgr", POLYGON_USDT_ASSET_ID.clone()),
        ("nep245:v2_1.omni.hot.tg:137_2jwTGwKRX3AEe7tyzDrxtDjEFgSt", POLYGON_WETH_ASSET_ID.clone()),
    ])
});

pub fn get_asset_id_from_near_asset(near_asset_id: &str) -> Option<AssetId> {
    NEAR_INTENTS_ASSETS
        .values()
        .flat_map(|assets| assets.iter())
        .find(|(_, v)| **v == near_asset_id)
        .map(|(k, _)| k.clone())
        .or_else(|| NEAR_INTENTS_PREVIOUS_ASSETS.get(near_asset_id).cloned())
}

pub fn supported_assets() -> Vec<SwapperChainAsset> {
    NEAR_INTENTS_ASSETS.iter().map(|(chain, assets)| SwapperChainAsset::Assets(*chain, assets.keys().cloned().collect())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::AssetType;
    use primitives::asset_constants::{APTOS_USDC_ASSET_ID, ARBITRUM_WETH_ASSET_ID, BASE_WETH_ASSET_ID, ETHEREUM_WETH_ASSET_ID, GNOSIS_WETH_ASSET_ID, OPTIMISM_WETH_ASSET_ID, POLYGON_WETH_ASSET_ID, STELLAR_USDC_ASSET_ID};

    #[test]
    fn test_get_asset_id_from_previous_near_asset() {
        assert_eq!(get_asset_id_from_near_asset("nep141:btc.omft.near"), Some(Chain::Bitcoin.as_asset_id()));
        assert_eq!(get_asset_id_from_near_asset(NEAR_INTENTS_BTC_NATIVE), Some(Chain::Bitcoin.as_asset_id()));
        assert_eq!(get_asset_id_from_near_asset("nep245:v2_1.omni.hot.tg:9745_11111111111111111111"), Some(Chain::Plasma.as_asset_id()));
        assert_eq!(get_asset_id_from_near_asset("nep245:v2_1.omni.hot.tg:56_2CMMyVTGZkeyNZTSvS5sarzfir6g"), Some(SMARTCHAIN_USDT_ASSET_ID.clone()));
        assert_eq!(get_asset_id_from_near_asset("nep245:v2_1.omni.hot.tg:137_2jwTGwKRX3AEe7tyzDrxtDjEFgSt"), Some(POLYGON_WETH_ASSET_ID.clone()));
        assert_eq!(get_asset_id_from_near_asset("nep245:v2_1.omni.hot.tg:43114_3atVJH3r5c4GqiSYmg9fECvjc47o"), Some(AVALANCHE_USDC_ASSET_ID.clone()));
    }

    #[test]
    fn test_get_asset_id() {
        let asset = SwapperQuoteAsset {
            id: "ethereum_0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48".into(),
            symbol: "USDC".into(),
            decimals: 6,
            asset_type: AssetType::ERC20,
        };

        let result = get_near_asset_id(&asset).unwrap();
        assert_eq!(result, NEAR_INTENTS_ETH_USDC);
    }

    #[test]
    fn test_new_asset_mappings() {
        let mappings = [
            (Chain::Abstract.as_asset_id(), NEAR_INTENTS_ABSTRACT_NATIVE),
            (ETHEREUM_WETH_ASSET_ID.clone(), NEAR_INTENTS_ETH_WETH),
            (ARBITRUM_WETH_ASSET_ID.clone(), NEAR_INTENTS_ARB_WETH),
            (BASE_WETH_ASSET_ID.clone(), NEAR_INTENTS_BASE_WETH),
            (OPTIMISM_WETH_ASSET_ID.clone(), NEAR_INTENTS_OPT_WETH),
            (OPTIMISM_USDT0_ASSET_ID.clone(), NEAR_INTENTS_OPT_USDT0),
            (POLYGON_WETH_ASSET_ID.clone(), NEAR_INTENTS_POL_WETH),
            (GNOSIS_WETH_ASSET_ID.clone(), NEAR_INTENTS_GNOSIS_WETH),
            (APTOS_USDC_ASSET_ID.clone(), NEAR_INTENTS_APT_USDC),
            (STELLAR_USDC_ASSET_ID.clone(), NEAR_INTENTS_STELLAR_USDC),
            (NEAR_USDT_ASSET_ID.clone(), NEAR_INTENTS_NEAR_USDT),
            (Chain::Robinhood.as_asset_id(), NEAR_INTENTS_HOOD_NATIVE),
            (Chain::Dash.as_asset_id(), NEAR_INTENTS_DASH_NATIVE),
            (ROBINHOOD_USDG_ASSET_ID.clone(), NEAR_INTENTS_HOOD_USDG),
            (ROBINHOOD_WETH_ASSET_ID.clone(), NEAR_INTENTS_HOOD_WETH),
            (Chain::SmartChain.as_asset_id(), NEAR_INTENTS_BSC_NATIVE),
            (SMARTCHAIN_USDC_ASSET_ID.clone(), NEAR_INTENTS_BSC_USDC),
            (SMARTCHAIN_USDT_ASSET_ID.clone(), NEAR_INTENTS_BSC_USDT),
            (Chain::Polygon.as_asset_id(), NEAR_INTENTS_POL_NATIVE),
            (POLYGON_USDC_ASSET_ID.clone(), NEAR_INTENTS_POL_USDC),
            (POLYGON_USDT_ASSET_ID.clone(), NEAR_INTENTS_POL_USDT),
            (Chain::AvalancheC.as_asset_id(), NEAR_INTENTS_AVAX_NATIVE),
            (AVALANCHE_USDC_ASSET_ID.clone(), NEAR_INTENTS_AVAX_USDC),
            (AVALANCHE_USDT_ASSET_ID.clone(), NEAR_INTENTS_AVAX_USDT),
            (ETHEREUM_USD1_ASSET_ID.clone(), NEAR_INTENTS_ETH_USD1),
            (SOLANA_USD1_ASSET_ID.clone(), NEAR_INTENTS_SOL_USD1),
        ];

        for (asset_id, near_asset_id) in mappings {
            assert_eq!(get_asset_id_from_near_asset(near_asset_id), Some(asset_id.clone()));
            assert_eq!(get_near_asset_id(&SwapperQuoteAsset::from(asset_id)).unwrap(), near_asset_id);
        }
    }

    #[test]
    fn test_supported_assets_contains_near() {
        let supported = supported_assets();
        let supported_chains = supported
            .iter()
            .map(|entry| match entry {
                SwapperChainAsset::All(chain) => *chain,
                SwapperChainAsset::Assets(chain, _) => *chain,
            })
            .collect::<Vec<_>>();

        assert!(supported_chains.contains(&Chain::Near));
    }
}
