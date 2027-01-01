use num_bigint::BigUint;
use primitives::swap::{CHAINFLIP_REFERRAL_ADDRESS, SwapStatus};
use primitives::{DateTime, TransactionAssetValue, TransactionSwapMetadata};
use serde::{Deserialize, Serialize};
use serde_serializers::deserialize_biguint_from_str;

use super::AssetsResponse;
use crate::chainflip::swap_status::{Failure, FillOrKillParams, RefundEgress, map_failure_reason, map_swap_status, remaining_seconds};
use crate::{SwapResult, SwapperProvider};

const BROKER_FEE_TYPE: &str = "broker";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusByTransactionHashRequest {
    pub transaction_hash: String,
}

#[derive(Debug, Deserialize)]
pub struct BrokerStatusResponse {
    pub status: BrokerSwapStatus,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrokerSwapStatus {
    state: String,
    source_asset: String,
    destination_asset: String,
    deposit_channel: Option<BrokerDepositChannel>,
    estimated_duration_seconds: Option<f64>,
    #[serde(default)]
    fees: Vec<BrokerSwapFee>,
    deposit: Option<BrokerDeposit>,
    swap_egress: Option<BrokerSwapEgress>,
    refund_egress: Option<BrokerRefundEgress>,
    fill_or_kill_params: Option<FillOrKillParams>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrokerDepositChannel {
    broker_commission_bps: u32,
    #[serde(default)]
    affiliate_brokers: Vec<BrokerAffiliate>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrokerAffiliate {
    account: String,
    commission_bps: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrokerSwapFee {
    #[serde(rename = "type")]
    fee_type: String,
    asset: String,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    amount_native: BigUint,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrokerDeposit {
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    amount_native: BigUint,
    witnessed_at: Option<u64>,
    failure: Option<Failure>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrokerSwapEgress {
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    amount_native: BigUint,
    transaction_reference: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrokerRefundEgress {
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    amount_native: BigUint,
    #[serde(flatten)]
    egress: RefundEgress,
}

impl BrokerSwapStatus {
    fn swap_status(&self) -> SwapStatus {
        map_swap_status(&self.state, self.swap_egress.is_some(), self.refund(), self.deposit_failure())
    }

    fn refund(&self) -> Option<&RefundEgress> {
        self.refund_egress.as_ref().map(|refund| &refund.egress)
    }

    fn deposit_failure(&self) -> Option<&Failure> {
        self.deposit.as_ref()?.failure.as_ref()
    }

    fn referral_fee(&self, assets: &AssetsResponse) -> Option<TransactionAssetValue> {
        let channel = self.deposit_channel.as_ref()?;
        let referral = channel.affiliate_brokers.iter().find(|broker| broker.account == CHAINFLIP_REFERRAL_ADDRESS && broker.commission_bps > 0)?;
        let total_bps = channel.broker_commission_bps + channel.affiliate_brokers.iter().map(|broker| broker.commission_bps).sum::<u32>();
        let fee = self.fees.iter().find(|fee| fee.fee_type == BROKER_FEE_TYPE)?;
        Some(TransactionAssetValue {
            asset_id: assets.asset_by_id(&fee.asset)?.id.clone(),
            value: &fee.amount_native * referral.commission_bps / total_bps,
        })
    }

    fn swap_metadata(&self, status: &SwapStatus, assets: &AssetsResponse) -> Option<TransactionSwapMetadata> {
        let from_asset = assets.asset_by_id(&self.source_asset)?;
        let from_value = self.deposit.as_ref()?.amount_native.clone();
        let to_asset = assets.asset_by_id(&self.destination_asset)?;
        let refund = self.refund_egress.as_ref().and_then(|refund| refund.egress.swap_refund(&from_asset.id, &refund.amount_native));
        let to_value = match status {
            SwapStatus::Completed => self.swap_egress.as_ref()?.amount_native.clone(),
            SwapStatus::AwaitingDeposit | SwapStatus::Pending | SwapStatus::Failed | SwapStatus::Refunded => self.fill_or_kill_params.as_ref()?.minimum_output(&from_value, from_asset, to_asset)?,
        };
        Some(
            TransactionSwapMetadata::new(from_asset.id.clone(), from_value, to_asset.id.clone(), to_value, SwapperProvider::Chainflip)
                .with_referral_fee(self.referral_fee(assets))
                .with_refund(refund),
        )
    }

    pub fn swap_result(&self, assets: &AssetsResponse) -> SwapResult {
        let status = self.swap_status();
        let metadata = self.swap_metadata(&status, assets);
        let reported = SwapResult { metadata, ..SwapResult::from(status) };
        match reported.status {
            SwapStatus::AwaitingDeposit | SwapStatus::Pending => SwapResult {
                eta_in_seconds: self
                    .estimated_duration_seconds
                    .and_then(|seconds| remaining_seconds(seconds, self.deposit.as_ref().and_then(|deposit| deposit.witnessed_at), DateTime::now())),
                ..reported
            },
            SwapStatus::Failed | SwapStatus::Refunded => SwapResult {
                reason: map_failure_reason(self.refund(), self.deposit_failure()),
                ..reported
            },
            SwapStatus::Completed => reported.with_payout(self.swap_egress.as_ref().and_then(|egress| egress.transaction_reference.clone())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::swap::SwapFailureReason;
    use primitives::{Chain, TransactionId, known_assets::ETHEREUM_USDC};

    fn status(json: &str) -> BrokerSwapStatus {
        serde_json::from_str::<BrokerStatusResponse>(json).unwrap().status
    }

    #[test]
    fn test_swap_result_completed() {
        assert_eq!(
            status(include_str!("./test/status_dot_to_sol.json")).swap_result(&AssetsResponse::mock()),
            SwapResult {
                metadata: Some(
                    TransactionSwapMetadata::new(Chain::Polkadot.as_asset_id(), 100000000000u64.into(), Chain::Solana.as_asset_id(), 102923756u64.into(), SwapperProvider::Chainflip)
                        .with_referral_fee(Some(TransactionAssetValue::new(ETHEREUM_USDC.id.clone(), 47576u64.into())))
                ),
                ..SwapResult::from(SwapStatus::Completed)
            }
        );
    }

    #[test]
    fn test_swap_result_payout() {
        let completed = status(
            r#"{"id":1,"status":{"state":"completed","sourceAsset":"sol.sol","destinationAsset":"btc.btc","deposit":{"amountNative":"150000000"},"swapEgress":{"amountNative":"17057","transactionReference":"b2077deb17d5ca25ec98eac26cf4002977f29404ccc9214a41e6822497ea4c14"}}}"#,
        );
        assert_eq!(
            completed.swap_result(&AssetsResponse::mock()).payout_transaction_id,
            Some(TransactionId::new(Chain::Bitcoin, "b2077deb17d5ca25ec98eac26cf4002977f29404ccc9214a41e6822497ea4c14".to_string()))
        );
    }

    #[test]
    fn test_swap_result_without_metadata() {
        let pending = status(r#"{"id":1,"status":{"state":"receiving","sourceAsset":"dot.hub","destinationAsset":"eth.eth","estimatedDurationSeconds":102.26}}"#);
        assert_eq!(
            pending.swap_result(&AssetsResponse::mock()),
            SwapResult {
                eta_in_seconds: Some(103),
                ..SwapResult::from(SwapStatus::Pending)
            }
        );

        let late = status(r#"{"id":1,"status":{"state":"sending","sourceAsset":"dot.hub","destinationAsset":"eth.eth","deposit":{"amountNative":"1","witnessedAt":1772283618000},"estimatedDurationSeconds":102.26}}"#);
        assert_eq!(late.swap_result(&AssetsResponse::mock()), SwapResult::pending(), "a late payout has no known time left");

        let rejected = status(include_str!("./test/status_dot_to_eth_rejected_refunded.json"));
        assert_eq!(
            rejected.swap_result(&AssetsResponse::mock()),
            SwapResult {
                reason: Some(SwapFailureReason::Rejected),
                ..SwapResult::from(SwapStatus::Refunded)
            }
        );

        let failed = status(r#"{"id":1,"status":{"state":"failed","sourceAsset":"dot.hub","destinationAsset":"eth.eth","deposit":{"amountNative":"50000000000"},"swap":{"swappedOutputAmountNative":"1000"}}}"#);
        assert_eq!(failed.swap_result(&AssetsResponse::mock()), SwapResult::from(SwapStatus::Failed));
    }

    #[test]
    fn test_swap_result_refunds() {
        let refund = Some(TransactionAssetValue::new(Chain::Polkadot.as_asset_id(), 92677658845u64.into()));
        let refunded = status(include_str!("./test/status_dot_to_usdc_refunded.json"));
        assert_eq!(
            refunded.swap_result(&AssetsResponse::mock()),
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(Chain::Polkadot.as_asset_id(), 100000000000u64.into(), ETHEREUM_USDC.id.clone(), 6696324u64.into(), SwapperProvider::Chainflip).with_refund(refund.clone())),
                ..SwapResult::from(SwapStatus::Refunded)
            }
        );

        let pending = BrokerSwapStatus {
            state: "swapping".to_string(),
            refund_egress: None,
            ..status(include_str!("./test/status_dot_to_usdc_refunded.json"))
        };
        assert_eq!(
            pending.swap_result(&AssetsResponse::mock()),
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(
                    Chain::Polkadot.as_asset_id(),
                    100000000000u64.into(),
                    ETHEREUM_USDC.id.clone(),
                    6696324u64.into(),
                    SwapperProvider::Chainflip
                )),
                ..SwapResult::pending()
            }
        );

        let partial = BrokerSwapStatus {
            swap_egress: Some(BrokerSwapEgress {
                amount_native: 1000u64.into(),
                transaction_reference: None,
            }),
            ..refunded
        };
        assert_eq!(
            partial.swap_result(&AssetsResponse::mock()),
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(Chain::Polkadot.as_asset_id(), 100000000000u64.into(), ETHEREUM_USDC.id.clone(), 1000u64.into(), SwapperProvider::Chainflip).with_refund(refund)),
                ..SwapResult::from(SwapStatus::Completed)
            },
            "the part that filled was paid out"
        );
    }
}
