use alloy_primitives::{U256, hex};
use alloy_sol_types::SolValue;
use alloy_sol_types::sol;
use primitives::{AssetBalance, AssetId, Chain};

use crate::multicall3::{IMulticall3, decode_call3_return};
use crate::u256::u256_to_biguint;

sol! {
    interface IERC20 {
        function name() public view virtual returns (string memory);
        function symbol() public view virtual returns (string memory);
        function decimals() public view virtual returns (uint8);
        function balanceOf(address account) external view returns (uint256);
        function allowance(address owner, address spender) external view returns (uint256);

        function transfer(address to, uint256 value) external returns (bool);
        function transferFrom(address from, address to, uint256 value) external returns (bool);
        function approve(address spender, uint256 value) external returns (bool);
        function increaseAllowance(address spender, uint256 addedValue) external returns (bool);
        function increaseApproval(address spender, uint256 addedValue) external returns (bool);
    }
}

fn decode_abi_string(hex_data: &str) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let bytes_data = hex::decode(hex_data)?;
    if bytes_data.is_empty() {
        return Ok(String::new());
    }
    String::abi_decode(&bytes_data).or_else(|_| String::from_utf8(bytes_data).map(|s| s.trim_matches('\0').to_string()).map_err(|utf8_error| utf8_error.to_string().into()))
}

fn decode_abi_uint8(hex_data: &str) -> Result<u8, Box<dyn std::error::Error + Send + Sync>> {
    let bytes_data = hex::decode(hex_data)?;
    let value_u256 = U256::abi_decode(&bytes_data)?;
    let value = u8::try_from(value_u256).map_err(|error| error.to_string())?;

    Ok(value)
}

pub fn decode_token_metadata(name_hex: &str, symbol_hex: &str, decimals_hex: &str) -> Result<(String, String, u8), Box<dyn std::error::Error + Send + Sync>> {
    let name = decode_abi_string(name_hex)?;
    let symbol = decode_abi_string(symbol_hex)?;
    let decimals = decode_abi_uint8(decimals_hex)?;
    if symbol.is_empty() {
        return Err("Invalid token metadata: symbol is empty".into());
    }
    let name = if name.is_empty() { symbol.clone() } else { name };
    Ok((name, symbol, decimals))
}

pub fn map_token_balances(token_ids: Vec<String>, results: Vec<IMulticall3::Result>, chain: Chain) -> Result<Vec<AssetBalance>, Box<dyn std::error::Error + Send + Sync>> {
    if token_ids.len() != results.len() {
        return Err(format!("{chain} multicall returned {} results for {} tokens", results.len(), token_ids.len()).into());
    }
    let (balances, failures): (Vec<_>, Vec<_>) = token_ids
        .into_iter()
        .zip(results)
        .map(|(token_id, result)| {
            let balance = decode_call3_return::<IERC20::balanceOfCall>(&result)?;
            Ok(AssetBalance::new(AssetId::from(chain, Some(token_id)), u256_to_biguint(&balance)))
        })
        .partition(Result::is_ok);
    match failures.into_iter().next() {
        Some(Err(error)) if balances.is_empty() => Err(error),
        _ => balances.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{TOKEN_DAI_ADDRESS, TOKEN_USDC_ADDRESS};
    use num_bigint::BigUint;

    #[test]
    fn test_map_token_balances() {
        let token_ids = vec![TOKEN_USDC_ADDRESS.to_string(), TOKEN_DAI_ADDRESS.to_string()];
        let balance = |token_id: &str, value: u64| AssetBalance::new(AssetId::from(Chain::Ethereum, Some(token_id.to_string())), BigUint::from(value));
        let usdc = IMulticall3::Result::mock(U256::from(123_456).abi_encode());
        let dai_with_trailing_words = IMulticall3::Result::mock([U256::from(25_143_945).abi_encode(), vec![0; 64]].concat());
        let missing_contract = IMulticall3::Result::mock(vec![]);
        let reverted = IMulticall3::Result {
            success: false,
            returnData: Default::default(),
        };

        assert_eq!(
            map_token_balances(token_ids.clone(), vec![usdc.clone(), dai_with_trailing_words], Chain::Ethereum).unwrap(),
            vec![balance(TOKEN_USDC_ADDRESS, 123_456), balance(TOKEN_DAI_ADDRESS, 25_143_945)]
        );
        for failed in [missing_contract.clone(), reverted.clone()] {
            assert_eq!(map_token_balances(token_ids.clone(), vec![failed, usdc.clone()], Chain::Ethereum).unwrap(), vec![balance(TOKEN_DAI_ADDRESS, 123_456)]);
        }
        assert!(map_token_balances(token_ids.clone(), vec![missing_contract, reverted], Chain::Ethereum).is_err());
        assert!(map_token_balances(token_ids, vec![usdc], Chain::Ethereum).is_err());
        assert_eq!(map_token_balances(vec![], vec![], Chain::Ethereum).unwrap(), vec![]);
    }

    #[test]
    fn test_decode_abi_string() {
        let bytes32_data = "0x4d616b6572000000000000000000000000000000000000000000000000000000";
        let result = decode_abi_string(bytes32_data).unwrap();

        assert_eq!(result, "Maker");

        let string_data = "0x0000000000000000000000000000000000000000000000000000000000000020000000000000000000000000000000000000000000000000000000000000000a5465746865722055534400000000000000000000000000000000000000000000";
        let result = decode_abi_string(string_data).unwrap();

        assert_eq!(result, "Tether USD");
    }
}
