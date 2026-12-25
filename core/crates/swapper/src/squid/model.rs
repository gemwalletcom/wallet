use primitives::swap::SwapStatus;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SquidStatusResponse {
    pub squid_transaction_status: SquidStatus,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SquidStatus {
    Success,
    Ongoing,
    PartialSuccess,
    NeedsGas,
    NotFound,
    #[serde(alias = "refund")]
    Refunded,
    #[serde(other)]
    Unknown,
}

impl SquidStatus {
    pub fn swap_status(&self) -> SwapStatus {
        match self {
            Self::Success | Self::PartialSuccess => SwapStatus::Completed,
            Self::NotFound => SwapStatus::AwaitingDeposit,
            Self::Ongoing | Self::NeedsGas | Self::Unknown => SwapStatus::Pending,
            Self::Refunded => SwapStatus::Refunded,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deserialize_status_response() {
        let result: SquidStatusResponse = serde_json::from_str(include_str!("../../testdata/squid/status_response.json")).unwrap();
        assert_eq!(result.squid_transaction_status, SquidStatus::Success);
        assert_eq!(result.squid_transaction_status.swap_status(), SwapStatus::Completed);

        let status = |value: &str| serde_json::from_value::<SquidStatus>(serde_json::json!(value)).unwrap().swap_status();
        assert_eq!(status("refunded"), SwapStatus::Refunded);
        assert_eq!(status("refund"), SwapStatus::Refunded);
        assert_eq!(status("failed_on_destination"), SwapStatus::Pending, "Squid can still retry or refund it");
    }
}
