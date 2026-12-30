use crate::{SwapperError, error::ProviderErrorResponse};
use num_bigint::BigUint;
use serde::{Deserialize, Serialize};
use serde_serializers::deserialize_biguint_from_str;

pub const DEPOSIT_TYPE_ORIGIN: &str = "ORIGIN_CHAIN";
pub const RECIPIENT_TYPE_DESTINATION: &str = "DESTINATION_CHAIN";
pub const DEFAULT_WAIT_TIME_MS: u32 = 1_024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppFee {
    pub recipient: String,
    pub fee: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuoteRequest {
    pub origin_asset: String,
    pub destination_asset: String,
    pub amount: String,
    pub referral: String,
    pub recipient: String,
    pub swap_type: SwapType,
    pub slippage_tolerance: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_fees: Option<Vec<AppFee>>,
    pub deposit_type: String,
    pub refund_to: String,
    pub refund_type: String,
    pub recipient_type: String,
    pub deadline: String,
    pub quote_waiting_time_ms: Option<u32>,
    pub dry: bool,
    pub deposit_mode: DepositMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SwapType {
    ExactInput,
    FlexInput,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DepositMode {
    #[default]
    Simple,
    Memo,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuoteResponse {
    pub quote_request: QuoteRequest,
    pub quote: Quote,
}

#[derive(Debug, Deserialize)]
pub(crate) struct DepositResponse {
    quote: DepositQuote,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DepositQuote {
    deposit_address: Option<String>,
}

impl DepositResponse {
    pub(crate) fn deposit_id(&self) -> Option<String> {
        self.quote.deposit_address.clone().filter(|address| !address.is_empty())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuoteResponseError {
    pub message: String,
}

impl QuoteResponseError {
    const BRIDGE_MINIMUM: &str = "Amount is too low for bridge";
    const BRIDGE_MINIMUM_VALUE: &str = "try at least ";
    const SWAP_LIMIT: &str = "minimum swap amount";

    fn min_amount(&self) -> Option<String> {
        self.message.split_once(Self::BRIDGE_MINIMUM_VALUE).map(|(_, minimum)| minimum.to_string())
    }
}

impl ProviderErrorResponse for QuoteResponseError {
    fn into_swapper_error(self) -> Option<SwapperError> {
        if [Self::BRIDGE_MINIMUM, Self::SWAP_LIMIT].iter().any(|minimum| self.message.contains(minimum)) {
            return Some(SwapperError::InputAmountError { min_amount: self.min_amount() });
        }
        Some(SwapperError::ComputeQuoteError(format!("Near Intents quote error: {}", self.message)))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub deposit_address: Option<String>,
    pub deposit_memo: Option<String>,
    pub deposit_mode: Option<DepositMode>,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub amount_in: BigUint,
    pub amount_in_formatted: String,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub min_amount_in: BigUint,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub amount_out: BigUint,
    pub amount_out_formatted: String,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub min_amount_out: BigUint,
    pub deadline: Option<String>,
    pub time_when_inactive: Option<String>,
    pub time_estimate: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerTransaction {
    pub origin_chain_tx_hashes: Vec<String>,
    #[serde(flatten)]
    pub swap: SwapTransaction,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapTransaction {
    pub status: String,
    pub origin_asset: String,
    pub destination_asset: String,
    pub amount_in: String,
    pub amount_out: String,
    pub refunded_amount: Option<String>,
    #[serde(default)]
    pub destination_chain_tx_hashes: Vec<String>,
    #[serde(default)]
    pub app_fees: Vec<AppFee>,
    pub refund_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerTransactionsQuery {
    pub search: String,
    pub number_of_transactions: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusQuery {
    pub deposit_address: String,
    pub deposit_memo: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusResponse {
    status: String,
    swap_details: StatusSwapDetails,
    quote_response: StatusQuoteResponse,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusSwapDetails {
    deposited_amount: Option<String>,
    amount_out: Option<String>,
    refunded_amount: Option<String>,
    destination_chain_tx_hashes: Vec<StatusTransaction>,
    refund_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StatusTransaction {
    hash: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusQuoteResponse {
    quote_request: StatusQuoteRequest,
    quote: StatusQuote,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusQuoteRequest {
    origin_asset: String,
    destination_asset: String,
    #[serde(default)]
    app_fees: Vec<AppFee>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusQuote {
    amount_in: String,
    amount_out: String,
}

impl From<StatusResponse> for SwapTransaction {
    fn from(response: StatusResponse) -> Self {
        let StatusQuoteResponse { quote_request, quote } = response.quote_response;
        Self {
            status: response.status,
            origin_asset: quote_request.origin_asset,
            destination_asset: quote_request.destination_asset,
            amount_in: response.swap_details.deposited_amount.unwrap_or(quote.amount_in),
            amount_out: response.swap_details.amount_out.unwrap_or(quote.amount_out),
            refunded_amount: response.swap_details.refunded_amount,
            destination_chain_tx_hashes: response.swap_details.destination_chain_tx_hashes.into_iter().map(|transaction| transaction.hash).collect(),
            app_fees: quote_request.app_fees,
            refund_reason: response.swap_details.refund_reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn test_quote_request_json() {
        let body = json!({
            "originAsset": "nep141:eth.omft.near",
            "destinationAsset": "nep141:sol.omft.near",
            "amount": "1000000000000000",
            "referral": "gemwallet",
            "recipient": "7g2rVN8fAAQdPh1mkajpvELqYa3gWvFXJsBLnKfEQfqy",
            "swapType": "FLEX_INPUT",
            "slippageTolerance": 100,
            "appFees": [{ "recipient": "gemwallet.near", "fee": 100 }],
            "depositType": "ORIGIN_CHAIN",
            "refundTo": "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7",
            "refundType": "ORIGIN_CHAIN",
            "recipientType": "DESTINATION_CHAIN",
            "deadline": "2026-12-30T00:00:00Z",
            "quoteWaitingTimeMs": null,
            "dry": true,
            "depositMode": "SIMPLE"
        });
        let mut unknown_field = body.clone();
        unknown_field["unknownField"] = json!(true);

        for request in [body.clone(), unknown_field] {
            let request: QuoteRequest = serde_json::from_value(request).unwrap();
            assert_eq!(serde_json::to_value(request).unwrap(), body);
        }
    }

    #[test]
    fn test_deposit_id() {
        let response: DepositResponse = serde_json::from_str(include_str!("testdata/quote_hypercore_to_ethereum_usdc.json")).unwrap();

        assert_eq!(response.deposit_id().as_deref(), Some("0x1085c5f70f7f7591d97da281a64688385455c2bd"));
    }
}
