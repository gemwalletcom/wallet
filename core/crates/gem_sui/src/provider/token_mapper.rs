use crate::models::SuiCoinMetadata;
use crate::types::TypeTag;
use primitives::{Asset, AssetId, AssetType, Chain};
use std::str::FromStr;

pub fn map_is_token_address(token_id: &str) -> bool {
    matches!(TypeTag::from_str(token_id), Ok(TypeTag::Struct(_)))
}

pub fn map_token_data(chain: Chain, token_id: &str, metadata: SuiCoinMetadata) -> Asset {
    Asset::new(AssetId::from_token(chain, token_id), metadata.name, metadata.symbol, metadata.decimals, AssetType::TOKEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_is_token_address() {
        assert!(map_is_token_address("0x5d4b302506645c37ff133b98c4b50a5ae14841659738d6d733d59d0d217a93bf::coin::COIN"));
        assert!(!map_is_token_address("invalid"));
        assert!(!map_is_token_address("0x123"));
        assert!(!map_is_token_address("0x5d4b302506645c37ff133b98c4b50a5ae14841659738d6d733d59d0d217a93bf"));
        assert!(!map_is_token_address("0x5d4b302506645c37ff133b98c4b50a5ae14841659738d6d733d59d0d217a93bf::coin"));
        assert!(!map_is_token_address("0x5d4b302506645c37ff133b98c4b50a5ae14841659738d6d733d59d0d217a93bf::coin::COIN extra"));
        assert!(!map_is_token_address("0xzz4b302506645c37ff133b98c4b50a5ae14841659738d6d733d59d0d217a93bf::coin::COIN"));
    }

    #[test]
    fn test_map_token_data() {
        let metadata = SuiCoinMetadata {
            name: "USD Coin".to_string(),
            symbol: "USDC".to_string(),
            decimals: 6,
        };
        let token_id = "0x5d4b302506645c37ff133b98c4b50a5ae14841659738d6d733d59d0d217a93bf::coin::COIN";

        let asset = map_token_data(Chain::Sui, token_id, metadata);

        assert_eq!(asset.name, "USD Coin");
        assert_eq!(asset.symbol, "USDC");
        assert_eq!(asset.decimals, 6);
        assert_eq!(asset.chain(), Chain::Sui);
        assert_eq!(asset.asset_type, AssetType::TOKEN);
    }
}
