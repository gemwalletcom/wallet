use num_bigint::BigUint;
use primitives::contract_constants::EVM_ZERO_ADDRESS;
use serde::{Deserialize, Serialize};
use serde_serializers::{deserialize_biguint_from_str, serialize_biguint};

use super::chain::SwapsXyzChain;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionRequest {
    pub action_type: String,
    pub sender: String,
    pub src_chain_id: u64,
    pub src_token: String,
    pub dst_chain_id: u64,
    pub dst_token: String,
    pub slippage: u32,
    pub amount: String,
    pub swap_direction: String,
    pub recipient: String,
    pub refund_to: String,
    pub return_deposit_address: bool,
    pub app_fees: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppFee {
    pub bps: u32,
    pub receiver_address: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResponse {
    pub vm_id: String,
    pub tx: AltVmTransaction,
    pub amount_in: TokenAmount,
    pub amount_out: TokenAmount,
    pub application_fee: TokenAmount,
    pub estimated_tx_time: f64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct DepositResponse {
    tx: DepositTransaction,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DepositTransaction {
    to: Option<String>,
    to_extra: Option<String>,
}

impl DepositResponse {
    pub(crate) fn deposit_id(&self) -> Option<String> {
        self.tx.to_extra.iter().chain(self.tx.to.iter()).find(|id| !id.is_empty()).cloned()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AltVmTransaction {
    pub to: String,
    pub to_extra: Option<String>,
    #[serde(deserialize_with = "deserialize_biguint_from_str", serialize_with = "serialize_biguint")]
    pub value: BigUint,
    pub chain_id: u64,
    pub chain_key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenAmount {
    #[serde(deserialize_with = "deserialize_biguint_from_str", serialize_with = "serialize_biguint")]
    pub amount: BigUint,
    pub chain_id: u64,
    pub address: String,
    pub decimals: u32,
    pub is_native: bool,
}

impl TokenAmount {
    pub(super) fn native_chain(&self) -> Option<SwapsXyzChain> {
        let chain = SwapsXyzChain::from_id(self.chain_id)?;
        (self.is_native && self.address == EVM_ZERO_ADDRESS && self.decimals == chain.decimals()).then_some(chain)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsResponse {
    pub paths: Vec<Path>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Path {
    pub chain_id: u64,
    pub tokens: Vec<PathToken>,
    pub supports_exact_amount_in: bool,
    pub amount_limits: AmountLimits,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathToken {
    pub address: String,
    pub is_native: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmountLimits {
    pub min_amount: String,
    pub max_amount: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusResponse {
    pub status: String,
    pub org: Option<StatusOrganization>,
    pub action_response: Option<StatusActionResponse>,
    pub dst_tx: Option<StatusTransaction>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusOrganization {
    pub app_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusTransaction {
    pub tx_hash: Option<String>,
    pub payment_token: Option<TokenAmount>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusActionResponse {
    pub amount_in: TokenAmount,
    pub amount_out: Option<TokenAmount>,
    pub application_fee: Option<TokenAmount>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsQuery {
    pub src_chain_id: u64,
    pub src_token: String,
    pub dst_chain_id: u64,
}

impl PathsQuery {
    pub fn native(source_chain_id: u64, destination_chain_id: u64) -> Self {
        Self {
            src_chain_id: source_chain_id,
            src_token: EVM_ZERO_ADDRESS.to_string(),
            dst_chain_id: destination_chain_id,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusQuery {
    pub tx_hash: String,
    pub chain_id: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deposit_id() {
        let memo: DepositResponse = serde_json::from_str(include_str!("testdata/action_response.json")).unwrap();
        let address: DepositResponse = serde_json::from_str(include_str!("testdata/action_sui_to_ton.json")).unwrap();

        assert_eq!(memo.deposit_id().as_deref(), Some("1234"));
        assert_eq!(address.deposit_id().as_deref(), Some("0x82d03c6b623f1e15164c9329b1c49e066ff7814be70ff86f8e19125292661040"));
    }
}
