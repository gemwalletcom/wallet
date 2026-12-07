use std::error::Error;

use gem_evm::contracts::erc20::decode_token_metadata;
use primitives::{Asset, AssetId, AssetType, Chain};

use crate::models::TriggerConstantContractResponse;

pub fn map_token_data(token_id: String, name: &TriggerConstantContractResponse, symbol: &TriggerConstantContractResponse, decimals: &TriggerConstantContractResponse) -> Result<Asset, Box<dyn Error + Send + Sync>> {
    let (name, symbol, decimals) = decode_token_metadata(name.get_constant_result()?, symbol.get_constant_result()?, decimals.get_constant_result()?)?;
    Ok(Asset::new(AssetId::from(Chain::Tron, Some(token_id)), name, symbol, u32::from(decimals), AssetType::TRC20))
}

#[cfg(test)]
mod tests {
    use primitives::asset_constants::TRON_USDT_TOKEN_ID;

    use super::*;

    #[test]
    fn test_map_token_data() {
        let name = TriggerConstantContractResponse::mock(
            "0000000000000000000000000000000000000000000000000000000000000020000000000000000000000000000000000000000000000000000000000000000a5465746865722055534400000000000000000000000000000000000000000000",
        );
        let symbol = TriggerConstantContractResponse::mock(
            "000000000000000000000000000000000000000000000000000000000000002000000000000000000000000000000000000000000000000000000000000000045553445400000000000000000000000000000000000000000000000000000000",
        );
        let decimals = TriggerConstantContractResponse::mock("0000000000000000000000000000000000000000000000000000000000000006");
        let empty = TriggerConstantContractResponse {
            constant_result: vec![],
            ..TriggerConstantContractResponse::mock("")
        };

        assert_eq!(
            map_token_data(TRON_USDT_TOKEN_ID.to_string(), &name, &symbol, &decimals).unwrap(),
            Asset::new(AssetId::from_token(Chain::Tron, TRON_USDT_TOKEN_ID), "Tether USD".to_string(), "USDT".to_string(), 6, AssetType::TRC20)
        );
        assert_eq!(map_token_data(TRON_USDT_TOKEN_ID.to_string(), &name, &empty, &decimals).unwrap_err().to_string(), "Empty response from Tron contract call");
    }
}
