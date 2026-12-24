use primitives::swap::{SwapFailureReason, SwapStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundEgress {
    witnessed_at: Option<u64>,
    failure: Option<Failure>,
}

impl RefundEgress {
    fn swap_status(&self) -> SwapStatus {
        if self.failure.is_some() {
            SwapStatus::Failed
        } else if self.witnessed_at.is_some() {
            SwapStatus::Refunded
        } else {
            SwapStatus::Pending
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Failure {
    reason: FailureReason,
}

impl Failure {
    fn failure_reason(&self) -> SwapFailureReason {
        match self.reason.name.as_str() {
            "BelowMinimumDeposit" => SwapFailureReason::BelowMinimum,
            "TransactionRejectedByBroker" => SwapFailureReason::Rejected,
            name => SwapFailureReason::Other(name.to_string()),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct FailureReason {
    #[serde(alias = "code")]
    name: String,
}

pub(super) fn map_swap_status(state: &str, has_swap_egress: bool, refund: Option<&RefundEgress>, deposit_failure: Option<&Failure>) -> SwapStatus {
    match state.to_ascii_lowercase().as_str() {
        "completed" if refund.is_some() && !has_swap_egress => SwapStatus::Refunded,
        "completed" => SwapStatus::Completed,
        "failed" if has_swap_egress => SwapStatus::Failed,
        "failed" => match (refund, deposit_failure) {
            (Some(refund), _) => refund.swap_status(),
            (None, Some(failure)) if failure.failure_reason() == SwapFailureReason::Rejected => SwapStatus::Pending,
            (None, _) => SwapStatus::Failed,
        },
        _ => SwapStatus::Pending,
    }
}

pub(super) fn map_failure_reason(refund: Option<&RefundEgress>, deposit_failure: Option<&Failure>) -> Option<SwapFailureReason> {
    deposit_failure.or_else(|| refund?.failure.as_ref()).map(Failure::failure_reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_swap_status_failed() {
        let rejected: Failure = serde_json::from_str(r#"{"reason":{"name":"TransactionRejectedByBroker"}}"#).unwrap();
        let below_minimum: Failure = serde_json::from_str(r#"{"reason":{"name":"BelowMinimumDeposit"}}"#).unwrap();
        let scheduled: RefundEgress = serde_json::from_str("{}").unwrap();
        let sent: RefundEgress = serde_json::from_str(r#"{"witnessedAt":1790000000000}"#).unwrap();
        let unsent: RefundEgress = serde_json::from_str(r#"{"failure":{"reason":{"name":"BroadcastAborted"}}}"#).unwrap();

        assert_eq!(map_swap_status("FAILED", false, None, Some(&rejected)), SwapStatus::Pending, "Chainflip schedules the refund up to an hour after the rejection");
        assert_eq!(map_swap_status("FAILED", false, Some(&scheduled), Some(&rejected)), SwapStatus::Pending, "the refund is not on its chain yet");
        assert_eq!(map_swap_status("FAILED", false, Some(&unsent), Some(&rejected)), SwapStatus::Failed, "nothing was sent back");
        assert_eq!(map_swap_status("FAILED", false, None, Some(&below_minimum)), SwapStatus::Failed, "Chainflip keeps a deposit this small");
        assert_eq!(map_swap_status("FAILED", true, Some(&sent), None), SwapStatus::Failed, "the refund covers only a part and the payout failed");
    }
}
