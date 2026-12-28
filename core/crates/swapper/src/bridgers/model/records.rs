use std::str::FromStr;

use num_bigint::BigUint;
use primitives::{
    AssetId, TransactionSwapMetadata, TransactionSwapReferralFee,
    swap::{SwapFailureReason, SwapStatus},
};
use serde::{Deserialize, Serialize};

use crate::{
    SwapperProvider,
    bridgers::asset::get_asset_id,
    fees::{DEFAULT_REFERRER, DEFAULT_SWAP_FEE_BPS, bps_of},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordsRequest {
    pub from_address: String,
    pub page_no: u32,
    pub page_size: u32,
}

impl RecordsRequest {
    pub fn new(from_address: String) -> Self {
        Self { from_address, page_no: 1, page_size: 50 }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RecordsData {
    pub list: Vec<Record>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub hash: String,
    pub status: RecordStatus,
    pub from_chain: String,
    pub to_chain: String,
    pub from_token_address: String,
    pub to_token_address: String,
    pub from_amount: String,
    pub to_amount: String,
    pub source: Option<String>,
    pub refund_reason: Option<String>,
}

impl Record {
    pub fn failure_reason(&self) -> Option<SwapFailureReason> {
        self.refund_reason.clone().filter(|reason| !reason.is_empty()).map(SwapFailureReason::Other)
    }

    pub fn swap_metadata(&self) -> Option<TransactionSwapMetadata> {
        let from_asset = get_asset_id(&self.from_chain, &self.from_token_address)?;
        let from_value = BigUint::from_str(&self.from_amount).ok()?;
        let to_asset = get_asset_id(&self.to_chain, &self.to_token_address)?;
        let to_value = BigUint::from_str(&self.to_amount).ok()?;
        let referral_fee = self.referral_fee(&from_asset, &from_value);
        Some(TransactionSwapMetadata::new(from_asset, from_value, to_asset, to_value, SwapperProvider::Bridgers).with_referral_fee(referral_fee))
    }

    fn referral_fee(&self, from_asset: &AssetId, from_value: &BigUint) -> Option<TransactionSwapReferralFee> {
        let is_charged = self.status == RecordStatus::ReceiveComplete && self.source.as_deref() == Some(DEFAULT_REFERRER);
        is_charged.then(|| TransactionSwapReferralFee {
            asset_id: from_asset.clone(),
            value: bps_of(from_value, DEFAULT_SWAP_FEE_BPS),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordStatus {
    ReceiveComplete,
    RefundComplete,
    WaitDepositSendFail,
    Timeout,
    #[serde(other)]
    Pending,
}

impl RecordStatus {
    pub fn swap_status(&self) -> SwapStatus {
        match self {
            Self::ReceiveComplete => SwapStatus::Completed,
            Self::RefundComplete => SwapStatus::Refunded,
            Self::WaitDepositSendFail => SwapStatus::Failed,
            Self::Timeout | Self::Pending => SwapStatus::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use primitives::{AssetId, Chain, asset_constants::SMARTCHAIN_USDT_ASSET_ID};

    use super::*;
    use crate::bridgers::model::BridgersResponse;

    #[test]
    fn test_record() {
        let response: BridgersResponse = serde_json::from_str(include_str!("../testdata/records.json")).unwrap();
        let records = serde_json::from_value::<RecordsData>(response.data).unwrap().list;
        let stable_to_bsc = &records[0];
        let bsc_to_ton = &records[1];

        assert_eq!(stable_to_bsc.hash, "0x72caf7f1d64a2270fbb608a3226bf3a7f68e5952e213d691253f3c90ef6086b5");
        assert_eq!(stable_to_bsc.status, RecordStatus::ReceiveComplete);
        assert_eq!(
            stable_to_bsc.swap_metadata(),
            Some(TransactionSwapMetadata {
                from_asset: AssetId::from_chain(Chain::Stable),
                from_value: BigUint::from(15_000_000_000_000_000_000u128),
                to_asset: AssetId::from_chain(Chain::SmartChain),
                to_value: BigUint::from(20_397_000_000_000_000u64),
                provider: Some("bridgers".to_string()),
                referral_fee: Some(TransactionSwapReferralFee {
                    asset_id: AssetId::from_chain(Chain::Stable),
                    value: BigUint::from(75_000_000_000_000_000u64),
                }),
                reason: None,
                refund: None,
            })
        );
        assert_eq!(
            Record {
                status: RecordStatus::RefundComplete,
                ..stable_to_bsc.clone()
            }
            .swap_metadata()
            .and_then(|metadata| metadata.referral_fee),
            None,
            "a refunded swap earns no fee"
        );
        assert_eq!(
            bsc_to_ton.swap_metadata(),
            Some(
                TransactionSwapMetadata::new(
                    AssetId::from_chain(Chain::SmartChain),
                    BigUint::from(30_000_000_000_000_000u64),
                    AssetId::from_chain(Chain::Ton),
                    BigUint::from(15_890_336_000u64),
                    SwapperProvider::Bridgers,
                )
                .with_referral_fee(Some(TransactionSwapReferralFee {
                    asset_id: AssetId::from_chain(Chain::SmartChain),
                    value: BigUint::from(150_000_000_000_000u64),
                }))
            )
        );
        assert_eq!(
            records[2].swap_metadata(),
            Some(TransactionSwapMetadata::new(
                AssetId::from_chain(Chain::XLayer),
                BigUint::from(184_463_564_813_506_330u64),
                SMARTCHAIN_USDT_ASSET_ID.clone(),
                BigUint::from_str("22785689000000000000").unwrap(),
                SwapperProvider::Bridgers,
            ))
        );
        assert_eq!(
            records[3].swap_metadata(),
            Some(TransactionSwapMetadata::new(
                AssetId::from_token(Chain::XLayer, "0x779Ded0c9e1022225f8E0630b35a9b54bE713736"),
                BigUint::from(20_000_000u64),
                SMARTCHAIN_USDT_ASSET_ID.clone(),
                BigUint::from_str("19930000000000000000").unwrap(),
                SwapperProvider::Bridgers,
            ))
        );
        assert_eq!(serde_json::from_str::<RecordStatus>(r#""refund_complete""#).unwrap(), RecordStatus::RefundComplete);
        assert_eq!(serde_json::from_str::<RecordStatus>(r#""wait_receive_send""#).unwrap(), RecordStatus::Pending);
    }

    #[test]
    fn test_a_timed_out_order_waits_for_its_refund_and_a_failed_deposit_is_final() {
        let status = |value: &str| serde_json::from_value::<RecordStatus>(serde_json::json!(value)).unwrap().swap_status();

        assert_eq!(status("timeout"), SwapStatus::Pending, "Bridgers refunds a deposit that timed out");
        assert_eq!(status("wait_refund_send"), SwapStatus::Pending);
        assert_eq!(status("wait_deposit_send_fail"), SwapStatus::Failed);
    }
}
