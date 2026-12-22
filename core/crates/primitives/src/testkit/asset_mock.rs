use crate::{
    Asset, AssetId, AssetType, Chain,
    asset_constants::{ETHEREUM_USDC_ASSET_ID, ETHEREUM_USDT_ASSET_ID, OPTIMISM_USDC_ASSET_ID, SOLANA_PYUSD_ASSET_ID, SOLANA_USDC_ASSET_ID, TON_USDT_ASSET_ID, TRON_USDT_ASSET_ID, XRP_RLUSD_TOKEN_ID, XRP_USDC_ASSET_ID},
};

impl Asset {
    pub fn mock() -> Self {
        Asset::from_chain(Chain::Ethereum)
    }

    pub fn mock_sol() -> Self {
        Asset::from_chain(Chain::Solana)
    }

    pub fn mock_spl_token() -> Self {
        Asset::new(SOLANA_USDC_ASSET_ID.clone(), "USD Coin".to_string(), "USDC".to_string(), 6, AssetType::SPL)
    }

    pub fn mock_spl_token_2022() -> Self {
        Asset::new(SOLANA_PYUSD_ASSET_ID.clone(), "PayPal USD".to_string(), "PYUSD".to_string(), 6, AssetType::SPL2022)
    }

    pub fn mock_ethereum_usdc() -> Self {
        Asset::new(ETHEREUM_USDC_ASSET_ID.clone(), "USD Coin".to_string(), "USDC".to_string(), 6, AssetType::ERC20)
    }

    pub fn mock_ethereum_usdt() -> Self {
        Asset::new(ETHEREUM_USDT_ASSET_ID.clone(), "Tether".to_string(), "USDT".to_string(), 6, AssetType::ERC20)
    }

    pub fn mock_optimism_usdc() -> Self {
        Asset::new(OPTIMISM_USDC_ASSET_ID.clone(), "USD Coin".to_string(), "USDC".to_string(), 6, AssetType::ERC20)
    }

    pub fn mock_hypercore_usdc() -> Self {
        Asset::new(AssetId::from_token(Chain::HyperCore, "usdc"), "USDC".to_string(), "USDC".to_string(), 6, AssetType::TOKEN)
    }

    pub fn mock_perpetual() -> Self {
        let token_id = AssetId::sub_token_id(&["perpetual".to_string(), "XRP".to_string()]);
        Asset::new(AssetId::from(Chain::HyperCore, Some(token_id)), "XRP".to_string(), "XRP".to_string(), 0, AssetType::PERPETUAL)
    }

    pub fn mock_ton_usdt() -> Self {
        Asset::new(TON_USDT_ASSET_ID.clone(), "Tether USD".to_string(), "USDT".to_string(), 6, AssetType::JETTON)
    }

    pub fn mock_tron_usdt() -> Self {
        Asset::new(TRON_USDT_ASSET_ID.clone(), "Tether USD".to_string(), "USDT".to_string(), 6, AssetType::TRC20)
    }

    pub fn mock_xrp_rlusd() -> Self {
        Asset::new(AssetId::from_token(Chain::Xrp, XRP_RLUSD_TOKEN_ID), "RLUSD".to_string(), "RLUSD".to_string(), 15, AssetType::TOKEN)
    }

    pub fn mock_xrp_usdc() -> Self {
        Asset::new(XRP_USDC_ASSET_ID.clone(), "USDC".to_string(), "USDC".to_string(), 15, AssetType::TOKEN)
    }

    pub fn mock_eth() -> Self {
        Asset::from_chain(Chain::Ethereum)
    }

    pub fn mock_btc() -> Self {
        Asset::from_chain(Chain::Bitcoin)
    }

    pub fn mock_erc20() -> Self {
        Asset::new(
            AssetId::from_token(Chain::Ethereum, "0xA0b86a33E6441066d64bb38954e41F6b4b925c59"),
            "USD Coin".to_string(),
            "USDC".to_string(),
            6,
            AssetType::ERC20,
        )
    }

    pub fn mock_with_chain(chain: Chain) -> Self {
        Asset::from_chain(chain)
    }

    pub fn mock_with_params(chain: Chain, token_id: Option<String>, name: String, symbol: String, decimals: u32, asset_type: AssetType) -> Self {
        Asset::new(AssetId::from(chain, token_id), name, symbol, decimals, asset_type)
    }
}
