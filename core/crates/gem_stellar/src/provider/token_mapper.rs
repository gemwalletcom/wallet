use crate::constants::{ED25519_PUBLIC_KEY_VERSION, STELLAR_DECIMALS};
use crate::models::common::StellarAsset;
use gem_encoding::decode_strkey;
use primitives::{Asset, AssetId, AssetType, Chain};

pub fn map_is_token_address(token_id: &str) -> bool {
    match AssetId::decode_token_id(token_id).as_slice() {
        [issuer] => is_account(issuer),
        [issuer, code] => is_account(issuer) && is_asset_code(code),
        _ => false,
    }
}

fn is_account(address: &str) -> bool {
    decode_strkey(address, ED25519_PUBLIC_KEY_VERSION).is_ok()
}

fn is_asset_code(code: &str) -> bool {
    (1..=12).contains(&code.len()) && code.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

pub fn map_token_data(asset: &StellarAsset, token_id: String, chain: Chain) -> Asset {
    Asset {
        id: AssetId::from(chain, Some(token_id)),
        name: asset.asset_code.clone(),
        symbol: asset.asset_code.clone(),
        decimals: STELLAR_DECIMALS,
        asset_type: AssetType::TOKEN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::asset_constants::STELLAR_USDC_TOKEN_ID;

    #[test]
    fn test_map_is_token_address() {
        let (issuer, _) = STELLAR_USDC_TOKEN_ID.split_once("::").unwrap();

        assert!(map_is_token_address(STELLAR_USDC_TOKEN_ID));
        assert!(map_is_token_address(issuer));
        assert!(!map_is_token_address(&format!("{issuer}::")));
        assert!(!map_is_token_address(&format!("{issuer}::USDC::USDC")));
        assert!(!map_is_token_address(&format!("{issuer}::USDC-1")));
        assert!(!map_is_token_address(&format!("{issuer}::ABCDEFGHIJKLM")));
        assert!(!map_is_token_address(&STELLAR_USDC_TOKEN_ID.replacen('A', "B", 1)));
        assert!(!map_is_token_address(&format!("{issuer}EXTRA")));
        assert!(!map_is_token_address("invalid"));
    }

    #[test]
    fn test_map_token_data() {
        let stellar_asset = StellarAsset {
            asset_code: "USDC".to_string(),
            asset_issuer: "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN".to_string(),
            contract_id: None,
        };
        let token_id = STELLAR_USDC_TOKEN_ID.to_string();
        let chain = Chain::Stellar;

        let result = map_token_data(&stellar_asset, token_id, chain);
        assert_eq!(result.symbol, "USDC");
        assert_eq!(result.chain(), Chain::Stellar);
    }
}
