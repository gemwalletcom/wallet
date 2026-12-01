use crate::models::{
    XrpSwap,
    rpc::{AccountInfo, AccountInfoResult, Fee},
};
use num_bigint::BigInt;
use primitives::{AssetId, Chain, FeePriority, FeeRate, GasPriceType, TransactionFee, TransactionInputType, TransactionLoadInput, TransactionLoadMetadata};
use std::error::Error;

const NORMAL_FEE_MULTIPLIER: u64 = 2;
const FAST_FEE_MULTIPLIER: u64 = 4;

pub fn map_fee_rates(fee: &Fee, input_type: &TransactionInputType) -> Result<Vec<FeeRate>, serde_json::Error> {
    let open_ledger_fee = match XrpSwap::from_input_type(input_type)? {
        Some(swap) if swap.is_batch() => fee.open_ledger_fee.max(fee.median_fee),
        Some(_) | None => fee.open_ledger_fee,
    };
    let base_fee = open_ledger_fee.max(fee.minimum_fee);
    Ok(vec![
        FeeRate::new(FeePriority::Normal, GasPriceType::regular(BigInt::from(base_fee * NORMAL_FEE_MULTIPLIER))),
        FeeRate::new(FeePriority::Fast, GasPriceType::regular(BigInt::from(base_fee * FAST_FEE_MULTIPLIER))),
    ])
}

pub fn map_transaction_fee(input: &TransactionLoadInput) -> Result<TransactionFee, Box<dyn Error + Send + Sync>> {
    match XrpSwap::from_input_type(&input.input_type)? {
        Some(swap) => Ok(TransactionFee::calculate(swap.fee_multiplier(), &input.gas_price, AssetId::from_chain(Chain::Xrp))),
        None => Ok(input.default_fee()),
    }
}

pub fn map_transaction_preload(account_result: AccountInfoResult, destination: Option<&AccountInfo>) -> Result<TransactionLoadMetadata, Box<dyn Error + Send + Sync>> {
    if let Some(account_data) = account_result.account_data {
        Ok(TransactionLoadMetadata::Xrp {
            sequence: account_data.sequence,
            block_number: account_result.ledger_current_index,
            is_destination_address_exist: destination.is_some(),
            is_destination_tag_required: destination.is_some_and(AccountInfo::is_destination_tag_required),
        })
    } else {
        Err("Account not found".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::ACCOUNT_FLAG_REQUIRE_DEST_TAG;
    use num_bigint::BigUint;
    use primitives::{
        Asset, TransactionInputType,
        swap::{SwapData, SwapQuoteData},
    };

    #[test]
    fn test_map_transaction_fee() {
        let batch = |swap: XrpSwap| SwapQuoteData {
            data: serde_json::to_string(&swap).unwrap(),
            ..SwapQuoteData::mock()
        };
        for (data, fee) in [
            (batch(XrpSwap { trust_line: true, ..XrpSwap::mock() }), 100),
            (batch(XrpSwap::mock()), 80),
            (batch(XrpSwap { fee: None, ..XrpSwap::mock() }), 20),
            (SwapQuoteData::new_transfer("rM27yzkCw6WA3T4g1sPaeC1kpxHUhuxRWn".to_string(), BigUint::from(10u64), None), 20),
        ] {
            let input = TransactionLoadInput {
                gas_price: GasPriceType::regular(BigInt::from(20)),
                ..TransactionLoadInput::mock_with_input_type(TransactionInputType::Swap {
                    from_asset: Asset::from_chain(Chain::Xrp),
                    to_asset: Asset::mock_xrp_rlusd(),
                    swap_data: SwapData { data, ..SwapData::mock() },
                })
            };

            assert_eq!(map_transaction_fee(&input).unwrap().fee, BigInt::from(fee));
        }
    }

    #[test]
    fn test_map_fee_rates() {
        let fee = |open_ledger_fee| Fee {
            minimum_fee: 10,
            open_ledger_fee,
            median_fee: 5000,
        };
        let transfer = TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Xrp) };
        let swap = |swap: XrpSwap| TransactionInputType::Swap {
            from_asset: Asset::from_chain(Chain::Xrp),
            to_asset: Asset::mock_xrp_rlusd(),
            swap_data: SwapData {
                data: SwapQuoteData {
                    data: serde_json::to_string(&swap).unwrap(),
                    ..SwapQuoteData::mock()
                },
                ..SwapData::mock()
            },
        };
        let single = swap(XrpSwap { fee: None, ..XrpSwap::mock() });
        let batch = swap(XrpSwap::mock());
        for (open_ledger_fee, input_type, normal, fast) in [
            (10, &transfer, 20, 40),
            (5000, &transfer, 10000, 20000),
            (5, &transfer, 20, 40),
            (10, &single, 20, 40),
            (10, &batch, 10000, 20000),
            (8000, &batch, 16000, 32000),
        ] {
            assert_eq!(
                map_fee_rates(&fee(open_ledger_fee), input_type).unwrap(),
                vec![
                    FeeRate::new(FeePriority::Normal, GasPriceType::regular(BigInt::from(normal))),
                    FeeRate::new(FeePriority::Fast, GasPriceType::regular(BigInt::from(fast)))
                ]
            );
        }
    }

    #[test]
    fn test_map_transaction_preload_with_account_data() {
        let account_result = AccountInfoResult {
            account_data: Some(AccountInfo {
                balance: 1000000,
                sequence: 12345,
                owner_count: 0,
                account: Some("rAccount123".to_string()),
                flags: Some(0),
                ledger_entry_type: Some("AccountRoot".to_string()),
            }),
            ledger_current_index: 67890,
        };

        let result = map_transaction_preload(account_result.clone(), None).unwrap();

        if let TransactionLoadMetadata::Xrp {
            sequence,
            block_number,
            is_destination_address_exist,
            is_destination_tag_required,
        } = result
        {
            assert_eq!(sequence, 12345);
            assert_eq!(block_number, 67890);
            assert!(!is_destination_address_exist);
            assert!(!is_destination_tag_required);
        } else {
            panic!("Expected XRP metadata");
        }

        let destination = AccountInfo {
            flags: Some(ACCOUNT_FLAG_REQUIRE_DEST_TAG),
            ..account_result.account_data.clone().unwrap()
        };
        let result = map_transaction_preload(account_result, Some(&destination)).unwrap();

        assert!(result.get_is_destination_address_exist().unwrap());
        assert!(result.is_memo_required());
    }

    #[test]
    fn test_map_transaction_preload_without_account_data() {
        let account_result = AccountInfoResult {
            account_data: None,
            ledger_current_index: 67890,
        };

        let result = map_transaction_preload(account_result, None);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "Account not found");
    }
}
