use num_bigint::BigUint;
use serde_serializers::deserialize_biguint_from_str;
use std::collections::BTreeMap;
use std::sync::LazyLock;

use primitives::swap::SwapStatus;
use primitives::{Asset, AssetId, Chain, DateTime, TransactionAssetValue, TransactionSwapMetadata, known_assets::*, swap::CHAINFLIP_REFERRAL_ADDRESS};
use serde::{Deserialize, Serialize};

use crate::chainflip::{
    broker::ChainflipAsset,
    chain::ChainflipChain,
    swap_status::{Failure, FillOrKillParams, RefundEgress, map_failure_reason, map_swap_status, remaining_seconds},
};
use crate::{SwapResult, SwapperChainAsset, SwapperError, SwapperProvider};

const BROKER_FEE_TYPE: &str = "BROKER";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapTxResponse {
    pub state: String,
    pub src_asset: String,
    pub src_chain: String,
    pub dest_asset: String,
    pub dest_chain: String,
    pub deposit: Option<SwapDeposit>,
    swap_egress: Option<SwapEgress>,
    refund_egress: Option<SwapRefundEgress>,
    fill_or_kill_params: Option<FillOrKillParams>,
    estimated_durations_seconds: Option<EstimatedDurations>,
    #[serde(default)]
    brokers: Vec<SwapBroker>,
    #[serde(default)]
    fees: Vec<SwapFee>,
}

impl SwapTxResponse {
    pub fn swap_status(&self) -> SwapStatus {
        map_swap_status(&self.state, self.swap_egress.is_some(), self.refund(), self.deposit_failure())
    }

    fn refund(&self) -> Option<&RefundEgress> {
        self.refund_egress.as_ref().map(|refund| &refund.egress)
    }

    fn deposit_failure(&self) -> Option<&Failure> {
        self.deposit.as_ref()?.failure.as_ref()
    }

    fn referral_fee(&self) -> Option<TransactionAssetValue> {
        let broker = self.brokers.iter().find(|broker| broker.account == CHAINFLIP_REFERRAL_ADDRESS && broker.commission_bps > 0)?;
        let total_bps: u32 = self.brokers.iter().map(|broker| broker.commission_bps).sum();
        let fee = self.fees.iter().find(|fee| fee.fee_type == BROKER_FEE_TYPE)?;
        Some(TransactionAssetValue {
            asset_id: chainflip_asset(&fee.chain, &fee.asset)?.id.clone(),
            value: &fee.amount * broker.commission_bps / total_bps,
        })
    }

    fn swap_metadata(&self, status: &SwapStatus) -> Option<TransactionSwapMetadata> {
        let from_asset = chainflip_asset(&self.src_chain, &self.src_asset)?;
        let from_value = self.deposit.as_ref()?.amount.clone();
        let to_asset = chainflip_asset(&self.dest_chain, &self.dest_asset)?;
        let refund = self.refund_egress.as_ref().and_then(|refund| refund.egress.swap_refund(&from_asset.id, &refund.amount));
        let to_value = match status {
            SwapStatus::Completed => self.swap_egress.as_ref()?.amount.clone(),
            SwapStatus::AwaitingDeposit | SwapStatus::Pending | SwapStatus::Failed | SwapStatus::Refunded => self.fill_or_kill_params.as_ref()?.minimum_output(&from_value, from_asset, to_asset)?,
        };
        Some(
            TransactionSwapMetadata::new(from_asset.id.clone(), from_value, to_asset.id.clone(), to_value, SwapperProvider::Chainflip)
                .with_referral_fee(self.referral_fee())
                .with_refund(refund),
        )
    }

    fn eta_in_seconds(&self, now: DateTime) -> Option<u32> {
        let durations = self.estimated_durations_seconds.as_ref()?;
        let durations = [durations.deposit, durations.swap, durations.egress];
        let (stages, started_at) = match self.state.as_str() {
            "WAITING" | "RECEIVING" => (&durations[..], None),
            "SWAPPING" => (&durations[1..], self.deposit.as_ref().and_then(|deposit| deposit.witnessed_at)),
            "SENDING" | "SENT" => (&durations[2..], self.swap_egress.as_ref().and_then(|egress| egress.scheduled_at)),
            _ => return None,
        };
        let estimated = stages.iter().copied().try_fold(0.0, |total, duration| {
            let duration = duration?;
            if !duration.is_finite() || duration < 0.0 {
                return None;
            }
            Some(total + duration)
        })?;
        remaining_seconds(estimated, started_at, now)
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SwapBroker {
    account: String,
    commission_bps: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SwapFee {
    chain: String,
    asset: String,
    #[serde(rename = "type")]
    fee_type: String,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    amount: BigUint,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EstimatedDurations {
    deposit: Option<f64>,
    swap: Option<f64>,
    egress: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapDeposit {
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub amount: BigUint,
    witnessed_at: Option<u64>,
    failure: Option<Failure>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SwapEgress {
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    amount: BigUint,
    scheduled_at: Option<u64>,
    tx_ref: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SwapRefundEgress {
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    amount: BigUint,
    #[serde(flatten)]
    egress: RefundEgress,
}

static ASSETS: LazyLock<Vec<(&'static str, u8, Asset)>> = LazyLock::new(|| {
    vec![
        ("BTC", 5, Asset::from_chain(Chain::Bitcoin)),
        ("DOT", 11, Asset::from_chain(Chain::Polkadot)),
        ("ETH", 1, Asset::from_chain(Chain::Ethereum)),
        ("USDC", 3, ETHEREUM_USDC.clone()),
        ("USDT", 8, ETHEREUM_USDT.clone()),
        ("WBTC", 14, ETHEREUM_WBTC.clone()),
        ("CBBTC", 21, ETHEREUM_CBBTC.clone()),
        ("FLIP", 2, ETHEREUM_FLIP.clone()),
        ("BNB", 19, Asset::from_chain(Chain::SmartChain)),
        ("USDT", 20, SMARTCHAIN_USDT.clone()),
        ("SOL", 9, Asset::from_chain(Chain::Solana)),
        ("USDC", 10, SOLANA_USDC.clone()),
        ("USDT", 16, SOLANA_USDT.clone()),
        ("TRX", 17, Asset::from_chain(Chain::Tron)),
        ("USDT", 18, TRON_USDT.clone()),
        ("ETH", 6, Asset::from_chain(Chain::Arbitrum)),
        ("USDC", 7, ARBITRUM_USDC.clone()),
        ("USDT", 15, ARBITRUM_USDT.clone()),
    ]
});

impl ChainflipAsset {
    pub(crate) fn from_asset_id(asset_id: &AssetId) -> Result<Self, SwapperError> {
        let (symbol, ..) = ASSETS.iter().find(|(.., asset)| asset.id == *asset_id).ok_or(SwapperError::NotSupportedAsset)?;
        let chain = ChainflipChain::from_chain(asset_id.chain).ok_or(SwapperError::NotSupportedChain)?;
        Ok(Self {
            chain: chain.as_ref().to_string(),
            asset: symbol.to_string(),
        })
    }

    pub fn asset_id(&self) -> Option<AssetId> {
        Some(chainflip_asset(&self.chain, &self.asset)?.id.clone())
    }
}

pub(crate) fn chainflip_asset_index(asset_id: &AssetId) -> Option<u8> {
    ASSETS.iter().find(|(.., asset)| asset.id == *asset_id).map(|(_, index, _)| *index)
}

pub static SUPPORTED_ASSETS: LazyLock<Vec<SwapperChainAsset>> = LazyLock::new(|| {
    let mut chains: BTreeMap<Chain, Vec<AssetId>> = BTreeMap::new();
    for (.., asset) in ASSETS.iter() {
        let tokens = chains.entry(asset.id.chain).or_default();
        if asset.id.token_id.is_some() {
            tokens.push(asset.id.clone());
        }
    }
    chains.into_iter().map(|(chain, tokens)| SwapperChainAsset::Assets(chain, tokens)).collect()
});

pub(crate) fn chainflip_asset(chain: &str, symbol: &str) -> Option<&'static Asset> {
    let chain = chain.parse::<ChainflipChain>().ok()?.to_chain();
    ASSETS.iter().find(|(asset_symbol, _, asset)| asset.id.chain == chain && *asset_symbol == symbol).map(|(.., asset)| asset)
}

pub fn map_swap_result(response: &SwapTxResponse) -> SwapResult {
    let status = response.swap_status();
    SwapResult {
        metadata: response.swap_metadata(&status),
        eta_in_seconds: response.eta_in_seconds(DateTime::now()),
        reason: map_failure_reason(response.refund(), response.deposit_failure()),
        ..SwapResult::from(status)
    }
    .with_payout(response.swap_egress.as_ref().and_then(|egress| egress.tx_ref.clone()))
}

#[cfg(test)]
pub mod test {
    use super::*;
    use primitives::TransactionId;
    use primitives::swap::SwapFailureReason;

    fn swap_response(json: &str) -> SwapTxResponse {
        serde_json::from_str(json).unwrap()
    }

    fn asset_value(asset_id: AssetId, value: u128) -> TransactionAssetValue {
        TransactionAssetValue::new(asset_id, value.into())
    }

    fn swap(from: TransactionAssetValue, to: TransactionAssetValue) -> TransactionSwapMetadata {
        TransactionSwapMetadata::new(from.asset_id, from.value, to.asset_id, to.value, SwapperProvider::Chainflip)
    }

    fn swap_result(status: SwapStatus, metadata: TransactionSwapMetadata) -> SwapResult {
        SwapResult {
            metadata: Some(metadata),
            ..SwapResult::from(status)
        }
    }

    #[test]
    fn test_map_swap_result_completed() {
        let eth_to_btc = swap(asset_value(Chain::Ethereum.as_asset_id(), 3190309612162680465), asset_value(Chain::Bitcoin.as_asset_id(), 9294445));
        let usdc_to_sol = swap(asset_value(ETHEREUM_USDC.id.clone(), 39991656), asset_value(Chain::Solana.as_asset_id(), 505634558));
        let sol_to_btc = swap(asset_value(Chain::Solana.as_asset_id(), 150000000), asset_value(Chain::Bitcoin.as_asset_id(), 17057));
        let sol_to_btc_with_fee = sol_to_btc.clone().with_referral_fee(Some(asset_value(ETHEREUM_USDC.id.clone(), 50873)));
        let partly_refunded = swap(asset_value(ETHEREUM_FLIP.id.clone(), 20000000000000000000000), asset_value(ETHEREUM_USDC.id.clone(), 391068240)).with_refund(Some(asset_value(ETHEREUM_FLIP.id.clone(), 17997308869248418043866)));

        for (json, metadata) in [
            (include_str!("./test/swap_eth_to_btc.json"), eth_to_btc),
            (include_str!("./test/swap_usdc_to_sol.json"), usdc_to_sol),
            (include_str!("./test/swap_sol_to_btc.json"), sol_to_btc),
            (include_str!("./test/swap_sol_to_btc_broker_fee.json"), sol_to_btc_with_fee),
            (include_str!("./test/swap_flip_to_usdc_partly_refunded.json"), partly_refunded),
        ] {
            let result = map_swap_result(&swap_response(json));
            assert_eq!((result.status, result.metadata), (SwapStatus::Completed, Some(metadata)));
        }
        assert_eq!(
            map_swap_result(&swap_response(include_str!("./test/swap_sol_to_btc_broker_fee.json"))).payout_transaction_id,
            Some(TransactionId::new(Chain::Bitcoin, "b2077deb17d5ca25ec98eac26cf4002977f29404ccc9214a41e6822497ea4c14".to_string()))
        );
    }

    #[test]
    fn test_map_swap_result_refunded() {
        let btc_to_usdt = swap(asset_value(Chain::Bitcoin.as_asset_id(), 710000), asset_value(ETHEREUM_USDT.id.clone(), 345240307));
        assert_eq!(
            map_swap_result(&swap_response(include_str!("./test/swap_btc_to_usdt_refunded.json"))),
            swap_result(SwapStatus::Refunded, btc_to_usdt.with_refund(Some(asset_value(Chain::Bitcoin.as_asset_id(), 708534)))),
            "the wanted amount is the least the swap would accept, never the returned one"
        );

        let deposit = asset_value(Chain::Solana.as_asset_id(), 650000000);
        let sol_to_usdc = swap(deposit.clone(), asset_value(ARBITRUM_USDC.id.clone(), 60183169));
        assert_eq!(
            map_swap_result(&swap_response(include_str!("./test/swap_sol_to_usdc_rejected_refunded.json"))),
            SwapResult {
                reason: Some(SwapFailureReason::Rejected),
                ..swap_result(SwapStatus::Refunded, sol_to_usdc.with_refund(Some(deposit)))
            },
            "a rejected deposit comes back whole"
        );

        assert_eq!(
            map_swap_result(&swap_response(include_str!("./test/swap_usdt_to_btc_rejected_refunded.json"))),
            SwapResult {
                reason: Some(SwapFailureReason::Rejected),
                ..SwapResult::from(SwapStatus::Refunded)
            },
            "a rejection without a minimum price has no wanted amount"
        );
    }

    #[test]
    fn test_map_swap_result_pending_eta_by_phase() {
        let sending = map_swap_result(&swap_response(include_str!("./test/swap_usdc_to_btc_pending.json")));
        let receiving = map_swap_result(&swap_response(include_str!("./test/swap_usdc_to_btc_receiving_eta.json")));
        let swapping = map_swap_result(&swap_response(include_str!("./test/swap_usdc_to_btc_swapping_eta.json")));

        assert_eq!(sending.status, SwapStatus::Pending);
        assert!(sending.metadata.is_none());
        assert_eq!(sending.eta_in_seconds, Some(102));
        assert_eq!(receiving.eta_in_seconds, Some(1920));
        assert_eq!(swapping.eta_in_seconds, Some(114));
    }

    #[test]
    fn test_eta_counts_down_once() {
        let now = DateTime::now();
        let since = |seconds: u64| Some(u64::try_from(now.timestamp_millis()).unwrap() - seconds * 1000);
        let mut swapping = swap_response(include_str!("./test/swap_usdc_to_btc_swapping_eta.json"));
        let mut sending = swap_response(include_str!("./test/swap_usdc_to_btc_pending.json"));

        for (elapsed, swapping_eta, sending_eta) in [(0, Some(114), Some(102)), (30, Some(84), Some(72)), (102, Some(12), None), (3600, None, None)] {
            swapping.deposit.as_mut().unwrap().witnessed_at = since(elapsed);
            sending.swap_egress = Some(SwapEgress {
                amount: BigUint::from(1u8),
                scheduled_at: since(elapsed),
                tx_ref: None,
            });
            assert_eq!((swapping.eta_in_seconds(now), sending.eta_in_seconds(now)), (swapping_eta, sending_eta), "{elapsed} seconds into the stage");
        }
    }

    #[test]
    fn test_eta_duration_validation() {
        let mut fractional = swap_response(include_str!("./test/swap_usdc_to_btc_receiving_eta.json"));
        fractional.estimated_durations_seconds = Some(EstimatedDurations {
            deposit: Some(0.4),
            swap: Some(0.4),
            egress: Some(0.4),
        });
        assert_eq!(fractional.eta_in_seconds(DateTime::now()), Some(2));

        for invalid in [-1.0, f64::NAN, f64::INFINITY, u32::MAX as f64 + 1.0] {
            let mut response = swap_response(include_str!("./test/swap_usdc_to_btc_receiving_eta.json"));
            response.estimated_durations_seconds.as_mut().unwrap().deposit = Some(invalid);
            assert_eq!(response.eta_in_seconds(DateTime::now()), None);
        }

        let mut zero = swap_response(include_str!("./test/swap_usdc_to_btc_receiving_eta.json"));
        zero.estimated_durations_seconds = Some(EstimatedDurations {
            deposit: Some(0.0),
            swap: Some(0.0),
            egress: Some(0.0),
        });
        assert_eq!(zero.eta_in_seconds(DateTime::now()), None);

        let mut terminal = swap_response(include_str!("./test/swap_usdc_to_btc_pending.json"));
        terminal.state = "COMPLETED".to_string();
        assert_eq!(terminal.eta_in_seconds(DateTime::now()), None);

        let mut overflow = swap_response(include_str!("./test/swap_usdc_to_btc_receiving_eta.json"));
        let durations = overflow.estimated_durations_seconds.as_mut().unwrap();
        durations.deposit = Some(u32::MAX as f64);
        durations.swap = Some(1.0);
        durations.egress = Some(1.0);
        assert_eq!(overflow.eta_in_seconds(DateTime::now()), None);

        let mut missing = swap_response(include_str!("./test/swap_usdc_to_btc_receiving_eta.json"));
        missing.estimated_durations_seconds.as_mut().unwrap().deposit = None;
        assert_eq!(missing.eta_in_seconds(DateTime::now()), None);
        missing.estimated_durations_seconds = None;
        assert_eq!(missing.eta_in_seconds(DateTime::now()), None);
    }

    #[test]
    fn test_map_swap_result_failed() {
        let usdt_to_btc = swap(asset_value(SMARTCHAIN_USDT.id.clone(), 565000000000000000000000), asset_value(Chain::Bitcoin.as_asset_id(), 983642400));
        assert_eq!(
            map_swap_result(&swap_response(include_str!("./test/swap_usdt_to_btc_payout_failed_refunded.json"))),
            swap_result(SwapStatus::Failed, usdt_to_btc.with_refund(Some(asset_value(SMARTCHAIN_USDT.id.clone(), 49560897184145547280285)))),
            "the payout failed and only a part came back"
        );

        let failed = SwapTxResponse {
            state: "FAILED".to_string(),
            ..swap_response(include_str!("./test/swap_eth_to_btc.json"))
        };
        assert_eq!(map_swap_result(&failed), SwapResult::from(SwapStatus::Failed));
    }

    #[test]
    fn test_map_swap_result_without_payout() {
        let btc_to_usdt = swap(asset_value(Chain::Bitcoin.as_asset_id(), 710000), asset_value(ETHEREUM_USDT.id.clone(), 345240307));
        for (state, status) in [("SWAPPING", SwapStatus::Pending), ("FAILED", SwapStatus::Failed)] {
            let response = SwapTxResponse {
                state: state.to_string(),
                refund_egress: None,
                ..swap_response(include_str!("./test/swap_btc_to_usdt_refunded.json"))
            };
            assert_eq!(map_swap_result(&response), swap_result(status, btc_to_usdt.clone()), "{state}");
        }
    }
}
