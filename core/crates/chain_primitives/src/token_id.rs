use alloy_primitives::Address;
use primitives::{AssetId, Chain, chain_aptos::is_fungible_asset_token_id};
use std::str::FromStr;

pub fn format_token_id(chain: Chain, token_id: String) -> Option<String> {
    match chain {
        Chain::Ethereum
        | Chain::SmartChain
        | Chain::Polygon
        | Chain::Arbitrum
        | Chain::Optimism
        | Chain::Base
        | Chain::AvalancheC
        | Chain::OpBNB
        | Chain::Fantom
        | Chain::Gnosis
        | Chain::Manta
        | Chain::Blast
        | Chain::ZkSync
        | Chain::Linea
        | Chain::Mantle
        | Chain::Celo
        | Chain::World
        | Chain::Sonic
        | Chain::SeiEvm
        | Chain::Abstract
        | Chain::Berachain
        | Chain::Ink
        | Chain::Unichain
        | Chain::Hyperliquid
        | Chain::Plasma
        | Chain::Monad
        | Chain::XLayer
        | Chain::Robinhood
        | Chain::Stable
        | Chain::Tempo
        | Chain::Arc => Address::from_str(&token_id).ok().map(|address| address.to_checksum(None)),
        Chain::Solana | Chain::Near | Chain::HyperCore => Some(token_id),
        Chain::Ton => gem_ton::Address::parse(&token_id).ok().map(|address| address.encode_bounceable()),
        Chain::Tron => (token_id.len() == 34 && token_id.starts_with('T')).then_some(token_id),
        Chain::Xrp => {
            if let Some((_, address)) = token_id.split_once('.')
                && address.starts_with('r')
            {
                return Some(address.to_string());
            }
            token_id.starts_with('r').then_some(token_id)
        }
        Chain::Algorand => token_id.parse::<u64>().ok().map(|token_id| token_id.to_string()),
        Chain::Sui => {
            if token_id.len() >= 64 && token_id.starts_with("0x") && token_id.matches("::").count() == 2 && !token_id.starts_with("0x0000000000000000000000000000000000000000000000000000000000000002") {
                Some(token_id)
            } else {
                None
            }
        }
        Chain::Stellar => {
            let (issuer, code) = token_id.split_once("::").or_else(|| token_id.split_once('-').map(|(code, issuer)| (issuer, code)))?;
            (issuer.len() == 56 && issuer.starts_with('G') && !code.is_empty()).then(|| AssetId::sub_token_id(&[issuer.to_string(), code.to_string()]))
        }
        Chain::Aptos => is_fungible_asset_token_id(&token_id).then_some(token_id),
        Chain::Bitcoin
        | Chain::BitcoinCash
        | Chain::Litecoin
        | Chain::Thorchain
        | Chain::Mayachain
        | Chain::Cosmos
        | Chain::Osmosis
        | Chain::Celestia
        | Chain::Doge
        | Chain::Dash
        | Chain::Zcash
        | Chain::Injective
        | Chain::Noble
        | Chain::Sei
        | Chain::Polkadot
        | Chain::Cardano
        | Chain::Lightning => None,
    }
}

#[cfg(test)]
mod tests {
    use primitives::asset_constants::{APTOS_USDC_TOKEN_ID, HYPERCORE_SPOT_USDC_TOKEN_ID, STELLAR_USDC_TOKEN_ID, SUI_WAL_TOKEN_ID, TON_USDT_TOKEN_ID, TRON_USDT_TOKEN_ID};

    use super::*;

    #[test]
    fn test_format_token_id_ethereum() {
        let chain = Chain::Ethereum;

        let valid_token_id = "0x1234567890abcdef1234567890abcdef12345678".to_string();
        let formatted_valid_token_id = format_token_id(chain, valid_token_id);

        assert_eq!(formatted_valid_token_id.unwrap(), "0x1234567890AbcdEF1234567890aBcdef12345678");
        assert_eq!(format_token_id(chain, "0x123".to_string()), None);
    }

    #[test]
    fn test_format_token_id_hypercore() {
        assert_eq!(format_token_id(Chain::HyperCore, "perpetual::BTC".to_string()), Some("perpetual::BTC".to_string()));
        assert_eq!(format_token_id(Chain::HyperCore, HYPERCORE_SPOT_USDC_TOKEN_ID.to_string()), Some(HYPERCORE_SPOT_USDC_TOKEN_ID.to_string()));
    }

    #[test]
    fn test_format_token_id_sui() {
        let chain = Chain::Sui;
        assert_eq!(format_token_id(chain, "0x1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef".to_string()), None);
        assert_eq!(format_token_id(chain, "0x2::sui::SUI".to_string()), None);
        assert_eq!(format_token_id(chain, SUI_WAL_TOKEN_ID.to_string()), Some(SUI_WAL_TOKEN_ID.to_string()));
        assert_eq!(format_token_id(chain, "0x0000000000000000000000000000000000000000000000000000000000000002::sui::SUI".to_string()), None);
    }

    #[test]
    fn test_format_token_id_aptos() {
        assert_eq!(format_token_id(Chain::Aptos, APTOS_USDC_TOKEN_ID.to_string()), Some(APTOS_USDC_TOKEN_ID.to_string()));
    }

    #[test]
    fn test_format_token_id_algorand() {
        let chain = Chain::Algorand;

        assert_eq!(format_token_id(chain, "38619275".to_string()), Some("38619275".to_string()));
        assert_eq!(format_token_id(chain, "3203964481".to_string()), Some("3203964481".to_string()));
        assert_eq!(format_token_id(chain, "-1".to_string()), None);
        assert_eq!(format_token_id(chain, "ALGO".to_string()), None);
    }

    #[test]
    fn test_format_token_id_tron() {
        let chain = Chain::Tron;

        let valid_token_id = TRON_USDT_TOKEN_ID.to_string();
        let formatted_valid_token_id = format_token_id(chain, valid_token_id.clone());
        assert_eq!(formatted_valid_token_id, Some(valid_token_id));

        assert_eq!(format_token_id(chain, "1234567890123456789012345678901234".to_string()), None);
        assert_eq!(format_token_id(chain, "T123".to_string()), None);
    }

    #[test]
    fn test_format_token_id_ton() {
        let chain = Chain::Ton;

        for token_id in [TON_USDT_TOKEN_ID, "UQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_p0p", "0:b113a994b5024a16719f69139328eb759596c38a25f59028b146fecdc3621dfe"] {
            assert_eq!(format_token_id(chain, token_id.to_string()), Some(TON_USDT_TOKEN_ID.to_string()), "{token_id}");
        }
        assert_eq!(format_token_id(chain, TRON_USDT_TOKEN_ID.to_string()), None);
        assert_eq!(format_token_id(chain, "EQinvalid".to_string()), None);
    }

    #[test]
    fn test_format_token_id_xrp() {
        let chain = Chain::Xrp;

        assert_eq!(
            format_token_id(chain, "534F4C4F00000000000000000000000000000000.rsoLo2S1kiGeCcn6hCUXVrCpGMWLrRrLZz".to_string()),
            Some("rsoLo2S1kiGeCcn6hCUXVrCpGMWLrRrLZz".to_string())
        );
        assert_eq!(format_token_id(chain, "rsoLo2S1kiGeCcn6hCUXVrCpGMWLrRrLZz".to_string()), Some("rsoLo2S1kiGeCcn6hCUXVrCpGMWLrRrLZz".to_string()));
    }

    #[test]
    fn test_format_token_id_stellar() {
        let chain = Chain::Stellar;

        assert_eq!(format_token_id(chain, STELLAR_USDC_TOKEN_ID.to_string()), Some(STELLAR_USDC_TOKEN_ID.to_string()));
        assert_eq!(format_token_id(chain, "USDC-GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN".to_string()), Some(STELLAR_USDC_TOKEN_ID.to_string()));
        assert_eq!(
            format_token_id(chain, "MXNe-GCQCNWT22JDLENQAVIE6DRJGHWAQ6EX2H5ABGPV55EJUPPZM5UA7KHZR".to_string()),
            Some("GCQCNWT22JDLENQAVIE6DRJGHWAQ6EX2H5ABGPV55EJUPPZM5UA7KHZR::MXNe".to_string())
        );
        assert_eq!(format_token_id(chain, "CCW67TSZV3SSS2HXMBQ5JFGCKJNXKZM7UQUWUZPUTHXSTZLEO7SJMI75".to_string()), None);
        assert_eq!(format_token_id(chain, "-GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN".to_string()), None);
        assert_eq!(format_token_id(chain, "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN".to_string()), None);
        assert_eq!(format_token_id(chain, "invalid".to_string()), None);
        assert_eq!(format_token_id(chain, "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN::".to_string()), None);
    }
}
