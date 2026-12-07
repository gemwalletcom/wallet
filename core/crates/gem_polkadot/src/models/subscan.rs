use num_bigint::BigUint;
use number_formatter::BigNumberFormatter;
use serde::{Deserialize, de};
use serde_serializers::deserialize_biguint_from_str;

const POLKADOT_DECIMALS: u32 = 10;

fn deserialize_dot_amount<'de, D>(deserializer: D) -> Result<BigUint, D::Error>
where
    D: de::Deserializer<'de>,
{
    let amount = String::deserialize(deserializer)?;
    BigNumberFormatter::value_from_amount_biguint(&amount, POLKADOT_DECIMALS).map_err(de::Error::custom)
}

#[derive(Debug, Deserialize)]
pub struct SubscanResponse {
    pub data: TransfersData,
}

#[derive(Debug, Deserialize)]
pub struct TransfersData {
    pub transfers: Option<Vec<SubscanTransfer>>,
}

#[derive(Debug, Deserialize)]
pub struct SubscanTransfer {
    #[serde(deserialize_with = "deserialize_dot_amount")]
    pub amount: BigUint,
    pub block_timestamp: i64,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub fee: BigUint,
    pub from: String,
    pub hash: String,
    pub success: bool,
    pub to: String,
}
