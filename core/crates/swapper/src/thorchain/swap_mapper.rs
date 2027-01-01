use primitives::{
    TransactionAssetValue, TransactionSwapMetadata,
    swap::{SwapStatus, THORCHAIN_REFERRAL_ADDRESS},
};

use super::constants::RUNE_ASSET;
use super::memo::ThorchainMemo;
use super::model::{TransactionCoin, TransactionStatus, TransactionStatusOutTx};
use crate::{SwapResult, SwapperProvider, fees::bps_of};

pub fn map_swap_result(response: &TransactionStatus) -> SwapResult {
    let status = response.swap_status();
    SwapResult {
        metadata: map_metadata(response, &status),
        eta_in_seconds: response.eta_in_seconds(),
        payout_transaction_id: response.payout_transaction_id(),
        ..SwapResult::from(status)
    }
}

fn map_metadata(response: &TransactionStatus, status: &SwapStatus) -> Option<TransactionSwapMetadata> {
    let transaction = response.tx.as_ref()?;
    let memo = ThorchainMemo::parse(&transaction.memo);
    let from = transaction.coins.first()?.asset_value()?;
    let payout = || response.destination_coin()?.asset_value();
    let minimum = || memo.as_ref()?.minimum_output();
    let to = match status {
        SwapStatus::Completed => payout(),
        SwapStatus::AwaitingDeposit | SwapStatus::Pending | SwapStatus::Failed => payout().or_else(minimum),
        SwapStatus::Refunded => minimum(),
    }?;
    let referral_fee = memo.and_then(|memo| map_referral_fee(response, status, &memo, &from));
    let refund = response.refund_coin().filter(|_| status.transaction_state().is_some()).and_then(TransactionCoin::asset_value);

    Some(
        TransactionSwapMetadata::new(from.asset_id, from.value, to.asset_id, to.value, SwapperProvider::Thorchain)
            .with_referral_fee(referral_fee)
            .with_refund(refund),
    )
}

fn map_referral_fee(response: &TransactionStatus, status: &SwapStatus, memo: &ThorchainMemo, from: &TransactionAssetValue) -> Option<TransactionAssetValue> {
    if memo.affiliate.as_deref() != Some(THORCHAIN_REFERRAL_ADDRESS) {
        return None;
    }
    let payout = response
        .payouts()
        .filter(|transaction| transaction.to_address.as_deref().is_some_and(|address| address != memo.address))
        .filter_map(TransactionStatusOutTx::coin)
        .find(|coin| coin.asset == RUNE_ASSET);
    match payout {
        Some(coin) => coin.asset_value(),
        None if *status == SwapStatus::Completed => Some(TransactionAssetValue::new(from.asset_id.clone(), bps_of(&from.value, memo.affiliate_bps.filter(|bps| *bps > 0)?))),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{
        Chain, TransactionId,
        asset_constants::{ETHEREUM_USDC_ASSET_ID, ETHEREUM_USDT_ASSET_ID, THORCHAIN_TCY_ASSET_ID, TRON_USDT_ASSET_ID},
    };

    fn status(json: &str) -> TransactionStatus {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn test_map_swap_result_completed() {
        let rune = Chain::Thorchain.as_asset_id();
        let cases = [
            (
                include_str!("testdata/tx_status_ltc_to_tron_usdt.json"),
                TransactionSwapMetadata::new(Chain::Litecoin.as_asset_id(), 160661010u64.into(), TRON_USDT_ASSET_ID.clone(), 79158429u64.into(), SwapperProvider::Thorchain)
                    .with_referral_fee(Some(TransactionAssetValue::new(rune.clone(), 107275600u64.into()))),
                Some(TransactionId::new(Chain::Tron, "544827704F9AD53F2D33209F73F7CC39C3AA5068481D87316ED189B322784222".to_string())),
            ),
            (
                include_str!("testdata/tx_status_ltc_to_eth.json"),
                TransactionSwapMetadata::new(Chain::Litecoin.as_asset_id(), 5000000u64.into(), Chain::Ethereum.as_asset_id(), 1243680000000000u64.into(), SwapperProvider::Thorchain)
                    .with_referral_fee(Some(TransactionAssetValue::new(rune.clone(), 3352043u64.into()))),
                Some(TransactionId::new(Chain::Ethereum, "0x68F5EBD1ED3F00118A58C177D403ECF132971D93F0C9E0B1086663F4F99CEDA3".to_string())),
            ),
            (
                include_str!("testdata/tx_status_bnb_to_eth_usdt.json"),
                TransactionSwapMetadata::new(Chain::SmartChain.as_asset_id(), 21300000000000000u64.into(), ETHEREUM_USDT_ASSET_ID.clone(), 12973781u64.into(), SwapperProvider::Thorchain)
                    .with_referral_fee(Some(TransactionAssetValue::new(rune.clone(), 15742200u64.into()))),
                Some(TransactionId::new(Chain::Ethereum, "0x2FF066BC2688F4CF099E1FEFD560ABADC731FCF25E2F2FAE432469DFCA7C0DFC".to_string())),
            ),
            (
                include_str!("testdata/tx_status_bnb_to_tron.json"),
                TransactionSwapMetadata::new(Chain::SmartChain.as_asset_id(), 20000000000000000u64.into(), Chain::Tron.as_asset_id(), 43070556u64.into(), SwapperProvider::Thorchain)
                    .with_referral_fee(Some(TransactionAssetValue::new(rune.clone(), 15555500u64.into()))),
                Some(TransactionId::new(Chain::Tron, "52591A72036B18604C540F3340E151F2BC7EBBD631C51B1250A3D86C74E1EAD7".to_string())),
            ),
            (
                include_str!("testdata/tx_status_eth_usdt_to_rune.json"),
                TransactionSwapMetadata::new(ETHEREUM_USDT_ASSET_ID.clone(), 8366000000u64.into(), rune, 2096315169517u64.into(), SwapperProvider::Thorchain)
                    .with_referral_fee(Some(TransactionAssetValue::new(ETHEREUM_USDT_ASSET_ID.clone(), 41830000u64.into()))),
                None,
            ),
            (
                include_str!("testdata/tx_status_tcy_to_eth_usdt.json"),
                TransactionSwapMetadata::new(THORCHAIN_TCY_ASSET_ID.clone(), 11921829956942u64.into(), ETHEREUM_USDT_ASSET_ID.clone(), 3809626562u64.into(), SwapperProvider::Thorchain)
                    .with_refund(Some(TransactionAssetValue::new(THORCHAIN_TCY_ASSET_ID.clone(), 7749189472011u64.into()))),
                Some(TransactionId::new(Chain::Ethereum, "0x1D8300FDC5A47ACA3E7D59791180229AE314C86ABA32C14E4975464491865576".to_string())),
            ),
            (
                include_str!("testdata/tx_status_bnb_to_avax_direct_affiliate.json"),
                TransactionSwapMetadata::new(
                    Chain::SmartChain.as_asset_id(),
                    50000000000000000u64.into(),
                    Chain::AvalancheC.as_asset_id(),
                    1060837360000000000u64.into(),
                    SwapperProvider::Thorchain,
                )
                .with_referral_fee(Some(TransactionAssetValue::new(Chain::Thorchain.as_asset_id(), 683105u64.into()))),
                Some(TransactionId::new(Chain::AvalancheC, "0x219EF5993AEB91E01A81BFBBC87FEF127A7797E859D2F187CBBD087A483A4B40".to_string())),
            ),
            (
                include_str!("testdata/tx_status_bnb_to_rune_memo_affiliate.json"),
                TransactionSwapMetadata::new(Chain::SmartChain.as_asset_id(), 10000000000000000u64.into(), Chain::Thorchain.as_asset_id(), 533821733u64.into(), SwapperProvider::Thorchain)
                    .with_referral_fee(Some(TransactionAssetValue::new(Chain::SmartChain.as_asset_id(), 50000000000000u64.into()))),
                None,
            ),
        ];

        for (json, metadata, payout_transaction_id) in cases {
            assert_eq!(
                map_swap_result(&status(json)),
                SwapResult {
                    metadata: Some(metadata),
                    payout_transaction_id,
                    ..SwapResult::from(SwapStatus::Completed)
                }
            );
        }
    }

    #[test]
    fn test_map_swap_result_pending() {
        let cases = [
            (include_str!("testdata/tx_status_btc_to_tron_pending.json"), 600, None),
            (
                include_str!("testdata/tx_status_bnb_to_tron_pending.json"),
                183,
                Some(
                    TransactionSwapMetadata::new(Chain::SmartChain.as_asset_id(), 20000000000000000u64.into(), Chain::Tron.as_asset_id(), 43070556u64.into(), SwapperProvider::Thorchain)
                        .with_referral_fee(Some(TransactionAssetValue::new(Chain::Thorchain.as_asset_id(), 15555500u64.into()))),
                ),
            ),
        ];

        for (json, eta_in_seconds, metadata) in cases {
            assert_eq!(
                map_swap_result(&status(json)),
                SwapResult {
                    metadata,
                    eta_in_seconds: Some(eta_in_seconds),
                    ..SwapResult::from(SwapStatus::Pending)
                }
            );
        }
    }

    #[test]
    fn test_map_swap_result_refunded() {
        let cases = [
            (include_str!("testdata/tx_status_btc_to_eth_usdc_refund.json"), None, "a memo without a minimum has no amount to show"),
            (
                include_str!("testdata/tx_status_btc_to_tron_usdt_refund.json"),
                Some(
                    TransactionSwapMetadata::new(Chain::Bitcoin.as_asset_id(), 20000000u64.into(), TRON_USDT_ASSET_ID.clone(), 9690000000u64.into(), SwapperProvider::Thorchain)
                        .with_refund(Some(TransactionAssetValue::new(Chain::Bitcoin.as_asset_id(), 19998608u64.into()))),
                ),
                "the memo minimum is the wanted amount",
            ),
        ];

        for (json, metadata, message) in cases {
            assert_eq!(
                map_swap_result(&status(json)),
                SwapResult {
                    metadata,
                    ..SwapResult::from(SwapStatus::Refunded)
                },
                "{message}"
            );
        }
    }

    #[test]
    fn test_map_swap_result_without_payout() {
        let mut response = status(include_str!("testdata/tx_status_btc_to_tron_usdt_refund.json"));
        response.out_txs = None;

        assert_eq!(
            map_swap_result(&response),
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(
                    Chain::Bitcoin.as_asset_id(),
                    20000000u64.into(),
                    TRON_USDT_ASSET_ID.clone(),
                    9690000000u64.into(),
                    SwapperProvider::Thorchain
                )),
                ..SwapResult::pending()
            },
            "the memo names the destination"
        );
    }

    #[test]
    fn test_map_swap_result_partial_refund() {
        let mut response = status(include_str!("testdata/tx_status_eth_to_zec_partial_refund.json"));
        let expected = SwapResult {
            metadata: Some(
                TransactionSwapMetadata::new(Chain::Ethereum.as_asset_id(), 2999212030000000000u64.into(), Chain::Zcash.as_asset_id(), 295236302u64.into(), SwapperProvider::Thorchain)
                    .with_refund(Some(TransactionAssetValue::new(Chain::Ethereum.as_asset_id(), 1619399510000000000u64.into()))),
            ),
            payout_transaction_id: Some(TransactionId::new(Chain::Zcash, "B".repeat(64))),
            ..SwapResult::from(SwapStatus::Completed)
        };

        assert_eq!(map_swap_result(&response), expected);

        response.out_txs.as_mut().unwrap().reverse();
        assert_eq!(map_swap_result(&response), expected, "the refund is never taken for the payout");
    }

    #[test]
    fn test_map_swap_result_partial_refund_pending() {
        let response = status(include_str!("testdata/tx_status_avax_usdt_to_eth_usdc_partial_refund_pending.json"));
        let result = map_swap_result(&response);
        let metadata = result.metadata.unwrap();

        assert_eq!(result.status, SwapStatus::Pending);
        assert_eq!(metadata.to, TransactionAssetValue::new(ETHEREUM_USDC_ASSET_ID.clone(), 55909924u64.into()));
        assert_eq!(metadata.refund, None);
    }

    #[test]
    fn test_map_swap_result_rune_refund_is_not_a_referral_fee() {
        let mut response = status(include_str!("testdata/tx_status_eth_to_zec_partial_refund.json"));
        let transaction = response.tx.as_mut().unwrap();
        transaction.memo = transaction.memo.replace(":sto:0", ":g1:50");
        response.out_txs.as_mut().unwrap().last_mut().unwrap().coins[0].asset = RUNE_ASSET.to_string();
        let metadata = map_swap_result(&response).metadata.unwrap();

        assert_eq!(metadata.referral_fee.unwrap().asset_id, Chain::Ethereum.as_asset_id());
        assert_eq!(metadata.refund.unwrap().asset_id, Chain::Thorchain.as_asset_id());
    }
}
