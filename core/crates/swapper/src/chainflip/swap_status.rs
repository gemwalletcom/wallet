use num_bigint::BigUint;
use num_traits::ToPrimitive;
use primitives::{
    Asset, AssetId, DateTime, TransactionAssetValue,
    swap::{SwapFailureReason, SwapStatus},
};
use serde::{Deserialize, Serialize};

use super::price::minimum_output;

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

    pub(super) fn swap_refund(&self, asset_id: &AssetId, value: &BigUint) -> Option<TransactionAssetValue> {
        (self.swap_status() == SwapStatus::Refunded).then(|| TransactionAssetValue::new(asset_id.clone(), value.clone()))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FillOrKillParams {
    #[serde(alias = "minimumPrice")]
    min_price: Option<String>,
}

impl FillOrKillParams {
    pub(super) fn minimum_output(&self, from_value: &BigUint, from_asset: &Asset, to_asset: &Asset) -> Option<BigUint> {
        minimum_output(from_value, self.min_price.as_deref()?, from_asset.decimals, to_asset.decimals)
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

pub(super) fn remaining_seconds(estimated: f64, started_at: Option<u64>, now: DateTime) -> Option<u32> {
    let elapsed = started_at.map_or(0, |started_at| now.timestamp_millis().saturating_sub_unsigned(started_at).max(0)).to_f64()? / 1000.0;
    Some(estimated - elapsed).filter(|remaining| remaining.is_finite() && *remaining > 0.0)?.ceil().to_u32()
}

pub(super) fn map_swap_status(state: &str, has_swap_egress: bool, refund: Option<&RefundEgress>, deposit_failure: Option<&Failure>) -> SwapStatus {
    match state.to_ascii_lowercase().as_str() {
        "completed" if has_swap_egress => SwapStatus::Completed,
        "completed" => refund.map_or(SwapStatus::Completed, RefundEgress::swap_status),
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
    use primitives::Chain;

    #[test]
    fn test_map_swap_status() {
        let rejected: Failure = serde_json::from_str(r#"{"reason":{"name":"TransactionRejectedByBroker"}}"#).unwrap();
        let below_minimum: Failure = serde_json::from_str(r#"{"reason":{"name":"BelowMinimumDeposit"}}"#).unwrap();
        let scheduled: RefundEgress = serde_json::from_str("{}").unwrap();
        let sent: RefundEgress = serde_json::from_str(r#"{"witnessedAt":1790000000000}"#).unwrap();
        let unsent: RefundEgress = serde_json::from_str(r#"{"failure":{"reason":{"name":"BroadcastAborted"}}}"#).unwrap();

        assert_eq!(map_swap_status("FAILED", false, None, Some(&rejected)), SwapStatus::Pending, "Chainflip schedules the refund up to an hour after the rejection");
        assert_eq!(map_swap_status("FAILED", false, Some(&scheduled), Some(&rejected)), SwapStatus::Pending, "the refund is not on its chain yet");
        assert_eq!(map_swap_status("FAILED", false, Some(&unsent), Some(&rejected)), SwapStatus::Failed, "nothing was sent back");
        assert_eq!(map_swap_status("FAILED", false, None, Some(&below_minimum)), SwapStatus::Failed, "Chainflip keeps a deposit this small");
        assert_eq!(map_swap_status("COMPLETED", false, Some(&sent), None), SwapStatus::Refunded);
        assert_eq!(map_swap_status("COMPLETED", false, Some(&scheduled), None), SwapStatus::Pending, "a final state is never asked for again");
        assert_eq!(map_swap_status("FAILED", true, Some(&sent), None), SwapStatus::Failed, "the refund covers only a part and the payout failed");
    }

    #[test]
    fn test_swap_refund() {
        let asset_id = Chain::Ethereum.as_asset_id();
        for (egress, expected) in [
            (r#"{"witnessedAt":1790000000000}"#, Some(TransactionAssetValue::new(asset_id.clone(), 1000u64.into()))),
            ("{}", None),
            (r#"{"failure":{"reason":{"name":"BroadcastAborted"}}}"#, None),
        ] {
            let egress: RefundEgress = serde_json::from_str(egress).unwrap();
            assert_eq!(egress.swap_refund(&asset_id, &1000u64.into()), expected, "only a refund seen on its chain is recorded");
        }
    }
}
