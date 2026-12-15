use std::error::Error;

use primitives::{Asset, AssetId, AssetType, Chain};

use crate::{Address, constants::STONFI_PTON_ADDRESSES, models::JettonMastersResponse};

const DEFAULT_JETTON_DECIMALS: u64 = 9;

pub fn map_token_data(token_id: &str, response: &JettonMastersResponse) -> Result<Asset, Box<dyn Error + Send + Sync>> {
    let master = response.jetton_masters.first().ok_or("missing jetton master")?;
    let indexed_info = response.metadata.get(&master.address).and_then(|metadata| metadata.token_info.iter().find(|info| info.valid));
    let inline_metadata = master.jetton_content.name.as_ref().zip(master.jetton_content.symbol.as_ref());
    let indexed_metadata = indexed_info.and_then(|info| info.name.as_ref().zip(info.symbol.as_ref()));
    let (name, symbol) = inline_metadata.or(indexed_metadata).ok_or("invalid jetton metadata")?;
    let decimals = master.jetton_content.decimals.or_else(|| indexed_info.and_then(|info| info.extra.as_ref()?.decimals)).unwrap_or(DEFAULT_JETTON_DECIMALS);
    let decimals = u32::from(u8::try_from(decimals).map_err(|_| "invalid jetton decimals")?);

    Ok(Asset::new(AssetId::from_token(Chain::Ton, token_id), name.clone(), symbol.clone(), decimals, AssetType::JETTON))
}

pub fn map_jetton_asset_id(master: &Address) -> AssetId {
    let token_id = master.encode_bounceable();
    if STONFI_PTON_ADDRESSES.contains(&token_id.as_str()) {
        AssetId::from_chain(Chain::Ton)
    } else {
        AssetId::from_token(Chain::Ton, &token_id)
    }
}

#[cfg(test)]
mod tests {
    use primitives::asset_constants::TON_DUST_TOKEN_ID;

    use super::*;

    fn decode(response: &str) -> JettonMastersResponse {
        serde_json::from_str(response).unwrap()
    }

    #[test]
    fn test_map_token_data() {
        assert_eq!(
            map_token_data(TON_DUST_TOKEN_ID, &decode(include_str!("../../testdata/jetton_master_dedust.json"))).unwrap(),
            Asset::new(AssetId::from_token(Chain::Ton, TON_DUST_TOKEN_ID), "DeDust".to_string(), "DUST".to_string(), 9, AssetType::JETTON)
        );
        assert_eq!(
            map_token_data("inline", &decode(include_str!("../../testdata/jetton_master_inline.json"))).unwrap(),
            Asset::new(AssetId::from_token(Chain::Ton, "inline"), "Inline Token".to_string(), "INL".to_string(), 8, AssetType::JETTON)
        );
        assert_eq!(
            map_token_data("indexed_decimals", &decode(include_str!("../../testdata/jetton_master_indexed_decimals.json"))).unwrap(),
            Asset::new(AssetId::from_token(Chain::Ton, "indexed_decimals"), "Indexed Token".to_string(), "IDX".to_string(), 6, AssetType::JETTON)
        );
        assert_eq!(map_token_data("missing", &decode(include_str!("../../testdata/jetton_master_missing.json"))).unwrap_err().to_string(), "missing jetton master");
        assert_eq!(
            map_token_data("invalid_token_info", &decode(include_str!("../../testdata/jetton_master_invalid_token_info.json"))).unwrap_err().to_string(),
            "invalid jetton metadata"
        );
        assert_eq!(
            map_token_data("missing_fields", &decode(include_str!("../../testdata/jetton_master_missing_fields.json"))).unwrap_err().to_string(),
            "invalid jetton metadata"
        );
        assert_eq!(
            map_token_data("invalid_decimals", &decode(include_str!("../../testdata/jetton_master_invalid_decimals.json"))).unwrap_err().to_string(),
            "invalid jetton decimals"
        );
    }
}
