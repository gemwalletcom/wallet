use num_bigint::BigUint;
#[cfg(feature = "rpc")]
use number_formatter::BigNumberFormatter;
use primitives::DateTime;
#[cfg(feature = "rpc")]
use serde::de;
use serde::{Deserialize, Serialize};

#[cfg(feature = "rpc")]
use crate::constants::STELLAR_DECIMALS;

#[cfg(feature = "rpc")]
fn deserialize_option_stellar_amount<'de, D>(deserializer: D) -> Result<Option<BigUint>, D::Error>
where
    D: de::Deserializer<'de>,
{
    let amount = Option::<String>::deserialize(deserializer)?;
    amount.map(|amount| BigNumberFormatter::value_from_amount_biguint(&amount, STELLAR_DECIMALS).map_err(de::Error::custom)).transpose()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StellarTransactionBroadcast {
    pub hash: Option<String>,
    #[serde(rename = "title")]
    pub error_message: Option<String>,
    pub tx_status: String,
    pub error_result_xdr: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StellarTransactionStatus {
    pub successful: bool,
    #[serde(deserialize_with = "serde_serializers::deserialize_biguint_from_str")]
    pub fee_charged: BigUint,
    pub hash: String,
}

#[cfg(feature = "rpc")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payment {
    pub id: String,
    pub transaction_successful: bool,
    pub transaction_hash: String,
    #[serde(rename = "type")]
    pub payment_type: String,

    pub asset_type: Option<String>,
    pub asset_code: Option<String>,
    pub asset_issuer: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "rpc", serde(deserialize_with = "deserialize_option_stellar_amount"))]
    pub amount: Option<BigUint>,
    pub source_asset_type: Option<String>,
    pub source_asset_code: Option<String>,
    pub source_asset_issuer: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "rpc", serde(deserialize_with = "deserialize_option_stellar_amount"))]
    pub source_amount: Option<BigUint>,
    #[serde(default)]
    #[cfg_attr(feature = "rpc", serde(deserialize_with = "deserialize_option_stellar_amount"))]
    pub destination_min: Option<BigUint>,

    pub created_at: DateTime,

    pub source_account: Option<String>,
    pub funder: Option<String>,
    pub account: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "rpc", serde(deserialize_with = "deserialize_option_stellar_amount"))]
    pub starting_balance: Option<BigUint>,

    pub transaction: Option<StellarPaymentTransaction>,
}

#[cfg(feature = "rpc")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StellarPaymentTransaction {
    pub memo: Option<String>,
    #[serde(default)]
    #[serde(deserialize_with = "serde_serializers::deserialize_option_biguint_from_str")]
    pub fee_charged: Option<BigUint>,
}

#[cfg(feature = "rpc")]
impl Payment {
    pub fn from_address(&self) -> Option<String> {
        use crate::constants::{TRANSACTION_TYPE_CREATE_ACCOUNT, TRANSACTION_TYPE_PAYMENT};
        match self.payment_type.as_str() {
            TRANSACTION_TYPE_PAYMENT => self.from.clone(),
            TRANSACTION_TYPE_CREATE_ACCOUNT => self.funder.clone(),
            _ => None,
        }
    }

    pub fn to_address(&self) -> Option<String> {
        use crate::constants::{TRANSACTION_TYPE_CREATE_ACCOUNT, TRANSACTION_TYPE_PAYMENT};
        match self.payment_type.as_str() {
            TRANSACTION_TYPE_PAYMENT => self.to.clone(),
            TRANSACTION_TYPE_CREATE_ACCOUNT => self.account.clone(),
            _ => None,
        }
    }

    pub fn get_state(&self) -> primitives::TransactionState {
        use primitives::TransactionState;
        match self.transaction_successful {
            true => TransactionState::Confirmed,
            false => TransactionState::Failed,
        }
    }

    pub fn get_value(&self) -> Option<BigUint> {
        use crate::constants::{TRANSACTION_TYPE_CREATE_ACCOUNT, TRANSACTION_TYPE_PAYMENT};
        match self.payment_type.as_str() {
            TRANSACTION_TYPE_PAYMENT => self.amount.clone(),
            TRANSACTION_TYPE_CREATE_ACCOUNT => self.starting_balance.clone(),
            _ => None,
        }
    }

    pub fn get_memo(&self) -> Option<String> {
        self.transaction.as_ref()?.memo.clone()
    }

    pub fn fee_charged(&self) -> BigUint {
        self.transaction.as_ref().and_then(|transaction| transaction.fee_charged.clone()).unwrap_or_else(|| BigUint::from(BASE_FEE_STROOPS))
    }
}

#[cfg(feature = "rpc")]
const BASE_FEE_STROOPS: u32 = 100;

const ORDER_DESCENDING: &str = "desc";
const JOIN_TRANSACTIONS: &str = "transactions";

#[derive(Debug, Clone, Serialize)]
pub struct PaymentsQuery {
    pub order: Option<&'static str>,
    pub limit: Option<usize>,
    pub include_failed: bool,
    pub cursor: Option<String>,
    pub join: &'static str,
}

impl Default for PaymentsQuery {
    fn default() -> Self {
        Self {
            order: None,
            limit: None,
            include_failed: true,
            cursor: None,
            join: JOIN_TRANSACTIONS,
        }
    }
}

impl PaymentsQuery {
    pub fn latest(limit: usize) -> Self {
        Self {
            order: Some(ORDER_DESCENDING),
            limit: Some(limit),
            ..Self::default()
        }
    }

    pub fn page(limit: usize, cursor: Option<String>) -> Self {
        Self {
            limit: Some(limit),
            cursor,
            ..Self::default()
        }
    }
}
