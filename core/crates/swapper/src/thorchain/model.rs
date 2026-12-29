use num_bigint::BigInt;
use primitives::{Chain, TransactionAssetValue, swap::SwapStatus};
use serde::{Deserialize, Serialize};
use serde_serializers::deserialize_bigint_from_str;

use super::{
    SIGNING_PERIOD_BLOCKS, THORCHAIN_BLOCK_SECONDS, TOKEN_SIGNING_PERIOD_BLOCKS,
    asset::THORChainAsset,
    chain::ChainName,
    constants::{REFUND_MEMO_PREFIX, THORCHAIN_INBOUND_ADDRESS, ZERO_HASH},
    quote_mapper,
};
use crate::{SwapperError, error::ProviderErrorResponse};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuoteSwapRequest {
    pub from_asset: String,
    pub to_asset: String,
    pub amount: String,
    pub affiliate: String,
    pub affiliate_bps: i64,
    pub streaming_interval: i64,
    pub streaming_quantity: i64,
    pub liquidity_tolerance_bps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuoteSwapResponse {
    pub expected_amount_out: String,
    #[serde(deserialize_with = "deserialize_bigint_from_str")]
    pub recommended_min_amount_in: BigInt,
    pub inbound_address: Option<String>,
    pub router: Option<String>,
    pub total_swap_seconds: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionStatus {
    pub tx: Option<TransactionStatusTx>,
    pub stages: TransactionStages,
    pub planned_out_txs: Option<Vec<PlannedOutTx>>,
    pub out_txs: Option<Vec<TransactionStatusOutTx>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedOutTx {
    pub chain: String,
    pub coin: TransactionCoin,
    pub refund: bool,
}

impl PlannedOutTx {
    fn external_chain(&self) -> Option<ChainName> {
        ChainName::from_symbol(&self.chain).filter(|name| name.chain() != Chain::Thorchain)
    }

    fn signing_period_blocks(&self, chain: ChainName) -> u32 {
        if chain.is_evm_chain() && THORChainAsset::from_name(&self.coin.asset).is_some_and(|asset| asset.is_token()) {
            TOKEN_SIGNING_PERIOD_BLOCKS
        } else {
            SIGNING_PERIOD_BLOCKS
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionStatusTx {
    pub chain: String,
    pub memo: String,
    pub coins: Vec<TransactionCoin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionCoin {
    pub asset: String,
    pub amount: String,
}

impl TransactionCoin {
    pub fn asset_value(&self) -> Option<TransactionAssetValue> {
        Some(THORChainAsset::from_name(&self.asset)?.asset_value(&self.amount))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionStages {
    inbound_confirmation_counted: Option<InboundConfirmationStage>,
    pub swap_status: Option<TransactionSwapStage>,
    outbound_delay: Option<OutboundDelayStage>,
    pub outbound_signed: Option<OutboundSignedStage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InboundConfirmationStage {
    remaining_confirmation_seconds: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionSwapStage {
    pub pending: bool,
    streaming: Option<StreamingSwapStage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StreamingSwapStage {
    interval: u32,
    quantity: u32,
    count: u32,
}

impl StreamingSwapStage {
    fn remaining_seconds(&self) -> u32 {
        self.quantity.saturating_sub(self.count).saturating_mul(self.interval).saturating_mul(THORCHAIN_BLOCK_SECONDS)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboundSignedStage {
    pub completed: bool,
    blocks_since_scheduled: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OutboundDelayStage {
    remaining_delay_seconds: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionStatusOutTx {
    pub id: String,
    pub chain: String,
    #[serde(default)]
    pub to_address: Option<String>,
    pub coins: Vec<TransactionCoin>,
    pub memo: Option<String>,
}

impl TransactionStatusOutTx {
    pub fn coin(&self) -> Option<&TransactionCoin> {
        self.coins.first()
    }

    pub fn is_refund(&self) -> bool {
        self.memo.as_deref().is_some_and(|memo| memo.starts_with(REFUND_MEMO_PREFIX))
    }
}

impl TransactionStatus {
    pub fn swap_status(&self) -> SwapStatus {
        let has_output = self.out_txs.as_ref().is_some_and(|transactions| !transactions.is_empty());
        let swap_done = self.stages.swap_status.as_ref().is_some_and(|s| !s.pending);
        let outbound_done = self.stages.outbound_signed.as_ref().is_none_or(|s| s.completed);

        if self.tx.is_none() {
            SwapStatus::AwaitingDeposit
        } else if !(swap_done && has_output && outbound_done) {
            SwapStatus::Pending
        } else if self.is_refunded() {
            SwapStatus::Refunded
        } else {
            SwapStatus::Completed
        }
    }

    pub fn destination_coin(&self) -> Option<&TransactionCoin> {
        self.payouts()
            .find(|transaction| transaction.id != ZERO_HASH && !transaction.id.is_empty())
            .and_then(TransactionStatusOutTx::coin)
            .or_else(|| self.planned_out_txs.iter().flatten().find(|transaction| !transaction.refund).map(|transaction| &transaction.coin))
            .or_else(|| self.payouts().find_map(TransactionStatusOutTx::coin))
    }

    pub fn payouts(&self) -> impl Iterator<Item = &TransactionStatusOutTx> {
        self.out_txs.iter().flatten().filter(|transaction| !transaction.is_refund())
    }

    pub fn refund_coin(&self) -> Option<&TransactionCoin> {
        self.out_txs.iter().flatten().find(|transaction| transaction.is_refund())?.coin()
    }

    pub(super) fn eta_in_seconds(&self) -> Option<u32> {
        if self.swap_status() != SwapStatus::Pending {
            return None;
        }

        let confirmation = self.stages.inbound_confirmation_counted.as_ref().and_then(|stage| stage.remaining_confirmation_seconds).unwrap_or_default();
        let streaming = self.stages.swap_status.as_ref().and_then(|stage| stage.streaming.as_ref()).map_or(0, StreamingSwapStage::remaining_seconds);
        let delay = self.stages.outbound_delay.as_ref().and_then(|stage| stage.remaining_delay_seconds).unwrap_or_default();
        let payout = self.payout_seconds().unwrap_or_default();
        [confirmation, streaming, delay, payout].into_iter().try_fold(0, u32::checked_add).filter(|seconds| *seconds > 0)
    }

    fn payout_seconds(&self) -> Option<u32> {
        let stage = self.stages.outbound_signed.as_ref().filter(|stage| !stage.completed)?;
        let (payout, chain) = self.planned_out_txs.iter().flatten().filter_map(|tx| Some((tx, tx.external_chain()?))).min_by_key(|(tx, _)| tx.refund)?;
        let allowance = quote_mapper::outbound_seconds(chain.chain());
        let Some(blocks) = stage.blocks_since_scheduled else {
            return Some(allowance);
        };
        let period = payout.signing_period_blocks(chain);
        let assigned_blocks = blocks % period;
        allowance
            .checked_sub(assigned_blocks.saturating_mul(THORCHAIN_BLOCK_SECONDS))
            .filter(|seconds| *seconds > 0)
            .or_else(|| (period - assigned_blocks).checked_mul(THORCHAIN_BLOCK_SECONDS)?.checked_add(allowance))
    }

    fn is_refunded(&self) -> bool {
        self.planned_out_txs.as_ref().is_some_and(|transactions| !transactions.is_empty() && transactions.iter().all(|transaction| transaction.refund))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteData {
    pub router_address: Option<String>,
    pub inbound_address: String,
}

impl RouteData {
    pub fn get_inbound_address(from_asset: &THORChainAsset, quote_inbound_address: Option<String>) -> Result<String, SwapperError> {
        if from_asset.chain.chain() == Chain::Thorchain {
            Ok(THORCHAIN_INBOUND_ADDRESS.to_string())
        } else {
            quote_inbound_address.ok_or(SwapperError::InvalidRoute)
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct InboundAddress {
    pub chain: String,
    pub address: String,
    pub router: Option<String>,
    pub halted: bool,
    pub global_trading_paused: Option<bool>,
    pub chain_trading_paused: Option<bool>,
    #[serde(deserialize_with = "deserialize_bigint_from_str")]
    pub dust_threshold: BigInt,
}

impl InboundAddress {
    pub(crate) fn is_swap_available(&self) -> bool {
        !self.halted && self.global_trading_paused != Some(true) && self.chain_trading_paused != Some(true)
    }
}

pub(crate) trait InboundAddressesExt {
    fn inbound_address_for_asset(&self, asset: &THORChainAsset) -> Result<Option<&InboundAddress>, SwapperError>;
}

impl InboundAddressesExt for [InboundAddress] {
    fn inbound_address_for_asset(&self, asset: &THORChainAsset) -> Result<Option<&InboundAddress>, SwapperError> {
        if asset.chain.chain() == Chain::Thorchain {
            return Ok(None);
        }

        self.iter().find(|address| address.chain == asset.chain.long_name()).map(Some).ok_or(SwapperError::InvalidRoute)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AsgardVault {
    pub addresses: Vec<VaultAddress>,
    pub routers: Vec<VaultRouter>,
}

impl AsgardVault {
    pub fn all_addresses(vaults: &[AsgardVault]) -> Vec<String> {
        vaults
            .iter()
            .flat_map(|vault| {
                let addrs = vault.addresses.iter().filter_map(|a| {
                    let chain = ChainName::from_symbol(&a.chain)?;
                    Some(chain.checksum_address(&a.address))
                });
                let routers = vault.routers.iter().filter_map(|r| {
                    let chain = ChainName::from_symbol(&r.chain)?;
                    Some(chain.checksum_address(&r.router))
                });
                addrs.chain(routers)
            })
            .collect()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct VaultAddress {
    pub chain: String,
    pub address: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VaultRouter {
    pub chain: String,
    pub router: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ErrorResponse {
    pub message: String,
}

impl ErrorResponse {
    const MIN_AMOUNT_PREFIX: &str = "recommended_min_amount_in: ";
    const DUST_THRESHOLD_MSG: &str = "amount less than dust threshold";
    const MIN_SWAP_AMOUNT_MSG: &str = "amount less than min swap amount";
    const TRANSACTION_NOT_FOUND_MSG: &str = "fail to parse tx id";

    pub fn is_input_amount_error(&self) -> bool {
        self.message.contains(Self::DUST_THRESHOLD_MSG) || self.message.contains(Self::MIN_SWAP_AMOUNT_MSG)
    }

    pub fn is_transaction_not_found(&self) -> bool {
        self.message.contains(Self::TRANSACTION_NOT_FOUND_MSG)
    }

    pub fn parse_min_amount(&self) -> Option<String> {
        self.message
            .find(Self::MIN_AMOUNT_PREFIX)
            .map(|start| self.message[start + Self::MIN_AMOUNT_PREFIX.len()..].chars().take_while(char::is_ascii_digit).collect())
            .filter(|s: &String| !s.is_empty())
    }
}

impl ProviderErrorResponse for ErrorResponse {
    fn into_swapper_error(self) -> Option<SwapperError> {
        if self.is_input_amount_error() {
            return Some(SwapperError::InputAmountError { min_amount: self.parse_min_amount() });
        }
        Some(SwapperError::ComputeQuoteError(self.message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_client::ClientError;

    #[test]
    fn test_into_swapper_error() {
        for (message, expected) in [
            ("amount less than min swap amount, recommended_min_amount_in: 100000", SwapperError::InputAmountError { min_amount: Some("100000".to_string()) }),
            ("trading is halted", SwapperError::ComputeQuoteError("trading is halted".to_string())),
        ] {
            let error = ClientError::Http {
                status: 400,
                body: format!(r#"{{"code":3,"message":"{message}","details":[]}}"#).into_bytes(),
            }
            .decode_body::<ErrorResponse>();
            assert_eq!(SwapperError::from(error), expected);
        }
    }

    #[test]
    fn test_swap_status_waits_for_swap_and_output() {
        let completed: TransactionStatus = serde_json::from_str(include_str!("testdata/tx_status_ltc_to_tron_usdt.json")).unwrap();
        assert_eq!(completed.swap_status(), SwapStatus::Completed);

        let mut swapping = completed.clone();
        swapping.stages.swap_status = Some(TransactionSwapStage { pending: true, streaming: None });
        assert_eq!(swapping.swap_status(), SwapStatus::Pending);

        for out_txs in [None, Some(vec![])] {
            assert_eq!(TransactionStatus { out_txs, ..completed.clone() }.swap_status(), SwapStatus::Pending);
        }
    }

    #[test]
    fn test_tx_status_refunded_btc_to_eth_usdc() {
        let status: TransactionStatus = serde_json::from_str(include_str!("testdata/tx_status_btc_to_eth_usdc_refund.json")).unwrap();
        assert_eq!(status.swap_status(), SwapStatus::Refunded);
        assert!(status.destination_coin().is_none());

        let scheduled = TransactionStatus {
            out_txs: None,
            stages: TransactionStages {
                outbound_signed: Some(OutboundSignedStage {
                    completed: false,
                    blocks_since_scheduled: Some(5),
                }),
                ..status.stages.clone()
            },
            ..status.clone()
        };
        assert_eq!(scheduled.swap_status(), SwapStatus::Pending);
        assert!(scheduled.destination_coin().is_none());
        assert_eq!(scheduled.eta_in_seconds(), Some(630));
    }

    #[test]
    fn test_inbound_addresses() {
        let inbound_addresses: Vec<InboundAddress> = serde_json::from_str(include_str!("testdata/inbound_addresses_bsc_halted.json")).unwrap();
        let bsc = THORChainAsset::from_asset_id(Chain::SmartChain.as_ref()).unwrap();
        let bitcoin = THORChainAsset::from_asset_id(Chain::Bitcoin.as_ref()).unwrap();
        let rune = THORChainAsset::from_asset_id(Chain::Thorchain.as_ref()).unwrap();
        let ethereum = THORChainAsset::from_asset_id(Chain::Ethereum.as_ref()).unwrap();

        let bsc_address = inbound_addresses.inbound_address_for_asset(&bsc).unwrap().unwrap();
        let bitcoin_address = inbound_addresses.inbound_address_for_asset(&bitcoin).unwrap().unwrap();

        assert_eq!(bsc_address.chain, "BSC");
        assert!(!bsc_address.is_swap_available());
        assert_eq!(bitcoin_address.chain, "BTC");
        assert!(bitcoin_address.is_swap_available());
        assert!(!InboundAddress { halted: true, ..bitcoin_address.clone() }.is_swap_available());
        assert!(
            !InboundAddress {
                global_trading_paused: Some(true),
                ..bitcoin_address.clone()
            }
            .is_swap_available()
        );
        assert!(
            !InboundAddress {
                chain_trading_paused: Some(true),
                ..bitcoin_address.clone()
            }
            .is_swap_available()
        );
        assert!(inbound_addresses.inbound_address_for_asset(&rune).unwrap().is_none());
        assert_eq!(inbound_addresses.inbound_address_for_asset(&ethereum).unwrap_err(), SwapperError::InvalidRoute);
    }

    #[test]
    fn test_get_inbound_address_thorchain() {
        let from_asset = THORChainAsset::from_asset_id("thorchain").unwrap();
        let result = RouteData::get_inbound_address(&from_asset, None);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), THORCHAIN_INBOUND_ADDRESS);
    }

    #[test]
    fn test_get_inbound_address_other_chain() {
        let from_asset = THORChainAsset::from_asset_id("ethereum").unwrap();
        let quote_address = "0x1234567890abcdef".to_string();
        let result = RouteData::get_inbound_address(&from_asset, Some(quote_address.clone()));

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), quote_address);
    }

    #[test]
    fn test_transaction_status_eta() {
        let mut status: TransactionStatus = serde_json::from_str(include_str!("testdata/tx_status_bnb_to_tron_pending.json")).unwrap();
        assert_eq!(status.swap_status(), SwapStatus::Pending);
        assert_eq!(status.eta_in_seconds(), Some(183));

        status.stages.swap_status = Some(TransactionSwapStage {
            pending: true,
            streaming: Some(StreamingSwapStage { interval: 2, quantity: 10, count: 4 }),
        });
        assert_eq!(status.eta_in_seconds(), Some(255));

        status.stages.swap_status = Some(TransactionSwapStage { pending: false, streaming: None });
        status.stages.inbound_confirmation_counted = None;
        status.stages.outbound_delay = None;
        assert_eq!(status.eta_in_seconds(), Some(63));

        status.planned_out_txs = None;
        assert_eq!(status.eta_in_seconds(), None);

        status.stages.inbound_confirmation_counted = Some(InboundConfirmationStage { remaining_confirmation_seconds: Some(0) });
        status.stages.outbound_delay = Some(OutboundDelayStage { remaining_delay_seconds: Some(0) });
        assert_eq!(status.eta_in_seconds(), None);

        status.stages.inbound_confirmation_counted = Some(InboundConfirmationStage {
            remaining_confirmation_seconds: Some(u32::MAX),
        });
        status.stages.outbound_delay = Some(OutboundDelayStage { remaining_delay_seconds: Some(1) });
        assert_eq!(status.eta_in_seconds(), None);

        let mut status: TransactionStatus = serde_json::from_str(include_str!("testdata/tx_status_btc_to_eth_usdc_outbound_late.json")).unwrap();
        assert_eq!(status.swap_status(), SwapStatus::Pending);
        assert_eq!(status.eta_in_seconds(), Some(1380));

        for (blocks_since_scheduled, eta) in [(None, 72), (Some(0), 72), (Some(5), 42), (Some(12), 5400), (Some(400), 3072), (Some(905), 42)] {
            status.stages.outbound_signed = Some(OutboundSignedStage { completed: false, blocks_since_scheduled });
            assert_eq!(status.eta_in_seconds(), Some(eta), "{blocks_since_scheduled:?}");
        }

        status.stages.outbound_signed = Some(OutboundSignedStage {
            completed: false,
            blocks_since_scheduled: Some(400),
        });
        status.planned_out_txs.as_mut().unwrap()[0].coin.asset = "ETH.ETH".to_string();
        assert_eq!(status.eta_in_seconds(), Some(1272));
    }

    #[test]
    fn test_tx_status_not_observed() {
        let json = r#"{"stages":{"inbound_observed":{"started":false,"final_count":0,"completed":false}}}"#;
        let status: TransactionStatus = serde_json::from_str(json).unwrap();

        assert_eq!(status.swap_status(), SwapStatus::AwaitingDeposit);
        assert!(status.tx.is_none());
        assert!(status.out_txs.is_none());
    }

    #[test]
    fn test_asgard_vaults_deserialization() {
        let vaults: Vec<AsgardVault> = serde_json::from_str(include_str!("testdata/asgard_vaults.json")).unwrap();
        let addresses = AsgardVault::all_addresses(&vaults);
        assert_eq!(vaults.len(), 2);
        assert!(!addresses.is_empty());
        assert_eq!(vaults[0].addresses.len(), 12);
        assert_eq!(vaults[0].routers.len(), 4);
        assert_eq!(vaults[0].addresses[0].chain, "BTC");
        assert_eq!(vaults[0].routers[0].chain, "ETH");
        assert_eq!(vaults[1].addresses.len(), 3);
        assert_eq!(vaults[1].routers.len(), 1);
    }

    #[test]
    fn test_error_response() {
        let error = ErrorResponse {
            message: "amount less than min swap amount (recommended_min_amount_in: 50570): invalid request".into(),
        };
        assert!(error.is_input_amount_error());
        assert_eq!(error.parse_min_amount(), Some("50570".into()));

        let error = ErrorResponse {
            message: "amount less than dust threshold: invalid request".into(),
        };
        assert!(error.is_input_amount_error());
        assert_eq!(error.parse_min_amount(), None);
    }

    #[test]
    fn test_quote_swap_response() {
        let response: QuoteSwapResponse = serde_json::from_str(r#"{"expected_amount_out":"42","recommended_min_amount_in":"50570","inbound_address":null,"router":null,"fees":{},"total_swap_seconds":null}"#).unwrap();

        assert_eq!(response.recommended_min_amount_in, BigInt::from(50570));
    }
}
