use num_bigint::BigUint;
use number_formatter::{BigNumberFormatter, NumberFormatterError};
use serde::{Deserialize, Serialize};
use serde_serializers::deserialize_u64_from_str;

use crate::constants::{ASSET_TYPE_NATIVE, STELLAR_DECIMALS};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    #[serde(deserialize_with = "deserialize_u64_from_str")]
    pub sequence: u64,
    #[serde(default)]
    pub subentry_count: u32,
    #[serde(default)]
    pub num_sponsoring: u32,
    #[serde(default)]
    pub num_sponsored: u32,
    pub balances: Vec<Balance>,
    pub thresholds: Thresholds,
    pub signers: Vec<Signer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thresholds {
    pub med_threshold: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Signer {
    pub key: String,
    pub weight: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountEmpty {
    pub id: Option<String>,
}

impl Account {
    pub fn token_balance(&self, token_id: &str) -> Option<&Balance> {
        let (issuer, code) = token_id.split_once("::")?;
        self.balances
            .iter()
            .find(|balance| balance.asset_issuer.as_deref() == Some(issuer) && balance.asset_code.as_deref() == Some(code) && balance.asset_type != ASSET_TYPE_NATIVE)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Balance {
    pub balance: String,
    pub asset_type: String,
    pub asset_code: Option<String>,
    pub asset_issuer: Option<String>,
    pub selling_liabilities: Option<String>,
    pub buying_liabilities: Option<String>,
    pub limit: Option<String>,
}

impl Balance {
    pub fn can_receive(&self, value: &BigUint) -> Result<bool, NumberFormatterError> {
        let Some(limit) = &self.limit else {
            return Ok(true);
        };
        let amount = |text: &str| BigNumberFormatter::value_from_amount_biguint(text, STELLAR_DECIMALS);
        let buying_liabilities = self.buying_liabilities.as_deref().map(amount).transpose()?.unwrap_or_default();
        Ok(amount(limit)? >= amount(&self.balance)? + buying_liabilities + value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::asset_constants::STELLAR_USDC_TOKEN_ID;

    #[test]
    fn test_balance_can_receive_up_to_its_limit() {
        let account: Account = serde_json::from_str(include_str!("../../testdata/balance.json")).unwrap();
        let usdc = account.token_balance(STELLAR_USDC_TOKEN_ID).unwrap();
        let room = BigUint::from(9_223_372_036_854_775_807u64 - 276_243_772);
        let with_liabilities = Balance {
            buying_liabilities: Some("0.0000005".to_string()),
            ..usdc.clone()
        };

        assert!(usdc.can_receive(&room).unwrap());
        assert!(!usdc.can_receive(&(&room + 1u32)).unwrap());
        assert!(!with_liabilities.can_receive(&(&room - 4u32)).unwrap());
        assert!(account.balances.iter().find(|balance| balance.asset_type == ASSET_TYPE_NATIVE).unwrap().can_receive(&room).unwrap());
        assert!(account.token_balance("GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN::EURC").is_none());
    }
}
