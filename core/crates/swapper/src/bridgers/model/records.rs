use std::str::FromStr;

use num_bigint::BigUint;
use number_formatter::BigNumberFormatter;
use primitives::{
    AssetId, TransactionAssetValue, TransactionSwapMetadata,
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
    pub to_hash: Option<String>,
    pub status: RecordStatus,
    pub from_chain: String,
    pub to_chain: String,
    pub from_token_address: String,
    pub to_token_address: String,
    pub from_amount: String,
    pub to_amount: String,
    pub from_decimals: Option<String>,
    pub source: Option<String>,
    pub refund_coin_amt: Option<String>,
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
        let refund = self.refund(&from_asset);
        Some(
            TransactionSwapMetadata::new(from_asset, from_value, to_asset, to_value, SwapperProvider::Bridgers)
                .with_referral_fee(referral_fee)
                .with_refund(refund),
        )
    }

    fn refund(&self, from_asset: &AssetId) -> Option<TransactionAssetValue> {
        let decimals = self.from_decimals.as_ref()?.parse().ok()?;
        let value = BigNumberFormatter::value_from_amount_biguint(self.refund_coin_amt.as_ref()?, decimals).ok()?;
        Some(TransactionAssetValue::new(from_asset.clone(), value))
    }

    fn referral_fee(&self, from_asset: &AssetId, from_value: &BigUint) -> Option<TransactionAssetValue> {
        let is_charged = self.status == RecordStatus::ReceiveComplete && self.source.as_deref() == Some(DEFAULT_REFERRER);
        is_charged.then(|| TransactionAssetValue {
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
    use primitives::{
        AssetId, Chain,
        asset_constants::{ARBITRUM_USDT_ASSET_ID, SMARTCHAIN_USDT_ASSET_ID, SOLANA_USDC_ASSET_ID},
    };

    use super::*;
    use crate::bridgers::model::BridgersResponse;

    #[test]
    fn test_record() {
        let response: BridgersResponse = serde_json::from_str(include_str!("../testdata/records.json")).unwrap();
        let records = serde_json::from_value::<RecordsData>(response.data).unwrap().list;
        let stable_to_bsc = &records[0];
        let bsc_to_ton = &records[1];

        assert_eq!(stable_to_bsc.hash, "0x72caf7f1d64a2270fbb608a3226bf3a7f68e5952e213d691253f3c90ef6086b5");
        assert_eq!(stable_to_bsc.to_hash.as_deref(), Some("0x393d85d11a2da035606855783b8fec247ffd72ad13545b09702c7c573dc24092"));
        assert_eq!(stable_to_bsc.status, RecordStatus::ReceiveComplete);
        assert_eq!(
            stable_to_bsc.swap_metadata(),
            Some(TransactionSwapMetadata {
                from: TransactionAssetValue::new(AssetId::from_chain(Chain::Stable), BigUint::from(15_000_000_000_000_000_000u128)),
                to: TransactionAssetValue::new(AssetId::from_chain(Chain::SmartChain), BigUint::from(20_397_000_000_000_000u64)),
                provider: Some("bridgers".to_string()),
                referral_fee: Some(TransactionAssetValue::new(AssetId::from_chain(Chain::Stable), BigUint::from(75_000_000_000_000_000u64))),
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
                .with_referral_fee(Some(TransactionAssetValue {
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
    fn test_a_refunded_record_keeps_what_came_back() {
        let response: BridgersResponse = serde_json::from_str(include_str!("../testdata/records_refunded.json")).unwrap();
        let records = serde_json::from_value::<RecordsData>(response.data).unwrap().list;
        let swap = |from: AssetId, paid: u64, to: AssetId, quoted: u64, refunded: u64| {
            Some(TransactionSwapMetadata::new(from.clone(), paid.into(), to, quoted.into(), SwapperProvider::Bridgers).with_refund(Some(TransactionAssetValue::new(from, refunded.into()))))
        };

        assert!(records.iter().all(|record| record.status.swap_status() == SwapStatus::Refunded));
        assert_eq!(
            records.iter().map(Record::swap_metadata).collect::<Vec<_>>(),
            vec![
                swap(AssetId::from_chain(Chain::Ton), 432_658_384_511, AssetId::from_chain(Chain::Ethereum), 211_360_624_285_714_286, 432_628_385_000),
                swap(AssetId::from_chain(Chain::Arbitrum), 5_903_605_197_384_000, SOLANA_USDC_ASSET_ID.clone(), 12_700_471, 5_901_000_000_000_000),
                swap(ARBITRUM_USDT_ASSET_ID.clone(), 20_999_900, AssetId::from_chain(Chain::Solana), 215_012_000, 20_999_800),
            ]
        );
    }

    #[test]
    fn test_a_timed_out_order_waits_for_its_refund_and_a_failed_deposit_is_final() {
        let status = |value: &str| serde_json::from_value::<RecordStatus>(serde_json::json!(value)).unwrap().swap_status();

        assert_eq!(status("timeout"), SwapStatus::Pending, "Bridgers refunds a deposit that timed out");
        assert_eq!(status("wait_refund_send"), SwapStatus::Pending);
        assert_eq!(status("wait_deposit_send_fail"), SwapStatus::Failed);
    }
}
