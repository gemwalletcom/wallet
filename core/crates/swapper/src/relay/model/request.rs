use num_bigint::BigUint;
use primitives::{decode_hex, swap::SwapStatus};
use serde::Deserialize;
use serde_serializers::deserialize_option_biguint_from_str;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RelayStatus {
    Pending,
    Waiting,
    Depositing,
    Submitted,
    Success,
    Completed,
    Failed,
    Failure,
    Refund,
    Refunded,
    #[serde(other)]
    Unknown,
}

impl RelayStatus {
    pub fn into_swap_status(self) -> SwapStatus {
        match self {
            RelayStatus::Waiting => SwapStatus::AwaitingDeposit,
            RelayStatus::Pending | RelayStatus::Depositing | RelayStatus::Submitted | RelayStatus::Unknown => SwapStatus::Pending,
            RelayStatus::Success | RelayStatus::Completed => SwapStatus::Completed,
            RelayStatus::Failed | RelayStatus::Failure => SwapStatus::Failed,
            RelayStatus::Refund | RelayStatus::Refunded => SwapStatus::Refunded,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRequestsResponse {
    pub requests: Vec<RelayRequest>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRequest {
    pub status: RelayStatus,
    pub data: Option<RelayRequestData>,
}

impl RelayRequest {
    pub fn swap_status(&self) -> SwapStatus {
        let refund_failed = self.data.as_ref().is_some_and(|data| data.refund_fail_reason.is_some());
        match self.status.clone().into_swap_status() {
            SwapStatus::Failed if !refund_failed => SwapStatus::Pending,
            status => status,
        }
    }

    pub fn has_input_transaction(&self, transaction_hashes: &[Vec<u8>]) -> bool {
        self.data
            .as_ref()
            .is_some_and(|data| data.in_txs.iter().filter_map(|transaction| decode_hex(transaction.tx_hash.as_deref()?).ok()).any(|hash| transaction_hashes.contains(&hash)))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRequestData {
    pub route: Option<RelayRoute>,
    #[serde(default)]
    pub in_txs: Vec<RelayRequestTransaction>,
    #[serde(default)]
    pub out_txs: Vec<RelayRequestTransaction>,
    pub app_fees: Option<RelayRequestAppFees>,
    pub fail_reason: Option<String>,
    pub refund_fail_reason: Option<String>,
    pub refund_currency_data: Option<RelayCurrencyDetail>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRequestAppFees {
    #[serde(default)]
    pub actual: Vec<RelayRequestAppFee>,
    pub currency: Option<RelayCurrency>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRequestAppFee {
    pub recipient: Option<String>,
    #[serde(default, deserialize_with = "deserialize_option_biguint_from_str")]
    pub amount: Option<BigUint>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRequestTransaction {
    pub tx_hash: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRoute {
    pub quoted: Option<RelayRouteSides>,
    pub actual: Option<RelayRouteSides>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRouteSides {
    pub origin: Option<RelayRouteSide>,
    pub destination: Option<RelayRouteSide>,
}

impl RelayRoute {
    pub fn currency_in(&self) -> Option<&RelayCurrencyDetail> {
        self.sides().find_map(|sides| sides.origin.as_ref()?.input_currency.as_ref())
    }

    pub fn currency_out(&self) -> Option<&RelayCurrencyDetail> {
        let destination = self.sides().find_map(|sides| sides.destination.as_ref()?.output_currency.as_ref());
        destination.or_else(|| self.sides().find_map(|sides| sides.origin.as_ref()?.output_currency.as_ref()))
    }

    fn sides(&self) -> impl Iterator<Item = &RelayRouteSides> {
        [&self.actual, &self.quoted].into_iter().flatten()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRouteSide {
    pub input_currency: Option<RelayCurrencyDetail>,
    pub output_currency: Option<RelayCurrencyDetail>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayCurrencyDetail {
    pub currency: RelayCurrency,
    pub amount: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayCurrency {
    pub chain_id: u64,
    pub address: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_has_input_transaction() {
        let response: RelayRequestsResponse = serde_json::from_str(include_str!("../testdata/request_ton_to_robinhood.json")).unwrap();
        let request = &response.requests[0];
        let depository_hash = decode_hex("e7844ac5fd48b3f5dcfbcecb34a8d5cfe2614ea6c4e4dc1cbd5b528db6ab5fac").unwrap();
        let other_hash = decode_hex("99b98b83646fbae04d5b86085f9af9fa785d506a7fcffad85547ab3112866956").unwrap();

        assert!(request.has_input_transaction(std::slice::from_ref(&depository_hash)));
        assert!(!request.has_input_transaction(&[other_hash]));
        assert!(!RelayRequest::mock_with_status(RelayStatus::Pending).has_input_transaction(&[depository_hash]));
    }

    #[test]
    fn test_relay_status_refund_maps_to_refunded() {
        let request: RelayRequest = serde_json::from_value(serde_json::json!({
            "status": "refund",
            "data": null
        }))
        .unwrap();

        assert_eq!(request.status.into_swap_status(), SwapStatus::Refunded);
    }

    #[test]
    fn test_a_failed_fill_waits_for_its_refund_unless_relay_says_none_will_come() {
        let status = |refund_fail_reason: Option<&str>| {
            serde_json::from_value::<RelayRequest>(serde_json::json!({
                "status": "failure",
                "data": { "refundFailReason": refund_fail_reason }
            }))
            .unwrap()
            .swap_status()
        };

        assert_eq!(status(None), SwapStatus::Pending, "Relay retries a failed fill or refunds it");
        assert_eq!(status(Some("AMOUNT_TOO_LOW_TO_REFUND")), SwapStatus::Failed);
    }
}
