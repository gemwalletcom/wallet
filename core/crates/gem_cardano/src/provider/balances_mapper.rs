use num_bigint::BigUint;
use primitives::{AssetBalance, Chain};

use crate::models::BalanceResponse;

pub fn map_balance_coin(response: Option<BalanceResponse>, chain: Chain) -> AssetBalance {
    let balance = response.and_then(|data| data.utxos.aggregate.sum.value).unwrap_or_else(|| "0".to_string());
    AssetBalance::new(chain.as_asset_id(), balance.parse::<BigUint>().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_balance_coin() {
        let funded: BalanceResponse = serde_json::from_str(r#"{"utxos":{"aggregate":{"sum":{"value":"1000000"}}}}"#).unwrap();
        let unfunded: BalanceResponse = serde_json::from_str(r#"{"utxos":{"aggregate":{"sum":{"value":null}}}}"#).unwrap();

        assert_eq!(map_balance_coin(Some(funded), Chain::Cardano), AssetBalance::new(Chain::Cardano.as_asset_id(), BigUint::from(1000000_u64)));
        assert_eq!(map_balance_coin(Some(unfunded), Chain::Cardano), AssetBalance::new_zero_balance(Chain::Cardano.as_asset_id()));
        assert_eq!(map_balance_coin(None, Chain::Cardano), AssetBalance::new_zero_balance(Chain::Cardano.as_asset_id()));
    }
}
