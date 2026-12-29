use num_bigint::{BigInt, BigUint, Sign};
use primitives::{AssetId, SwapProvider, TransactionSwapMetadata};

#[derive(Debug)]
pub struct BalanceDiff {
    pub asset_id: AssetId,
    pub diff: BigInt,
}

pub struct SwapMapper;

impl SwapMapper {
    pub fn map_swap(balance_diffs: &[BalanceDiff], fee: &BigUint, native_asset_id: &AssetId, provider: Option<SwapProvider>) -> Option<TransactionSwapMetadata> {
        let non_zero_diffs: Vec<&BalanceDiff> = balance_diffs.iter().filter(|diff| diff.diff != BigInt::from(0)).collect();

        if non_zero_diffs.len() != 2 {
            return None;
        }

        let first = non_zero_diffs.first()?;
        let second = non_zero_diffs.last()?;

        if (first.diff > BigInt::from(0)) == (second.diff > BigInt::from(0)) {
            return None;
        }

        let (sent_diff, received_diff) = if first.diff < BigInt::from(0) { (first, second) } else { (second, first) };

        let from_value = Self::calculate_actual_value(&sent_diff.diff, &sent_diff.asset_id, fee, native_asset_id);
        let to_value = Self::calculate_actual_value(&received_diff.diff, &received_diff.asset_id, fee, native_asset_id);

        if from_value == BigUint::from(0u8) {
            return None;
        }

        Some(TransactionSwapMetadata::from_provider_id(
            sent_diff.asset_id.clone(),
            from_value,
            received_diff.asset_id.clone(),
            to_value,
            provider.map(|provider| provider.as_ref().to_string()),
        ))
    }

    fn calculate_actual_value(amount: &BigInt, asset_id: &AssetId, fee: &BigUint, native_asset_id: &AssetId) -> BigUint {
        let magnitude = amount.magnitude();
        if asset_id != native_asset_id {
            return magnitude.clone();
        }
        match amount.sign() {
            Sign::Minus => {
                if magnitude >= fee {
                    magnitude - fee
                } else {
                    magnitude.clone()
                }
            }
            Sign::Plus => magnitude + fee,
            Sign::NoSign => magnitude.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::Chain;

    #[test]
    fn test_detect_simple_swap() {
        let native_asset = AssetId::from_chain(Chain::Ethereum);
        let token_asset = AssetId::from_token(Chain::Ethereum, "0x123");
        let fee = BigUint::from(1000u32);

        let balance_diffs = vec![
            BalanceDiff {
                asset_id: native_asset.clone(),
                diff: BigInt::from(-5000),
            },
            BalanceDiff {
                asset_id: token_asset.clone(),
                diff: BigInt::from(100),
            },
        ];

        let swap = SwapMapper::map_swap(&balance_diffs, &fee, &native_asset, Some(SwapProvider::UniswapV3)).unwrap();

        assert_eq!(swap.from.asset_id, native_asset);
        assert_eq!(swap.from.value, BigUint::from(4000u64));
        assert_eq!(swap.to.asset_id, token_asset);
        assert_eq!(swap.to.value, BigUint::from(100u64));
        assert_eq!(swap.provider, Some(SwapProvider::UniswapV3.as_ref().to_string()));
    }

    #[test]
    fn test_detect_token_to_native_swap() {
        let native_asset = AssetId::from_chain(Chain::Sui);
        let token_asset = AssetId::from_token(Chain::Sui, "0x123::usdc::USDC");
        let fee = BigUint::from(1u32);

        let balance_diffs = vec![
            BalanceDiff {
                asset_id: token_asset.clone(),
                diff: BigInt::from(-20),
            },
            BalanceDiff {
                asset_id: native_asset.clone(),
                diff: BigInt::from(9),
            },
        ];

        let swap = SwapMapper::map_swap(&balance_diffs, &fee, &native_asset, Some(SwapProvider::CetusClmm)).unwrap();

        assert_eq!(swap.from.asset_id, token_asset);
        assert_eq!(swap.from.value, BigUint::from(20u64));
        assert_eq!(swap.to.asset_id, native_asset);
        assert_eq!(swap.to.value, BigUint::from(10u64));
    }

    #[test]
    fn test_detect_token_to_token_swap() {
        let native_asset = AssetId::from_chain(Chain::Ethereum);
        let token_a = AssetId::from_token(Chain::Ethereum, "0x123");
        let token_b = AssetId::from_token(Chain::Ethereum, "0x456");
        let fee = BigUint::from(1000u32);

        let balance_diffs = vec![
            BalanceDiff {
                asset_id: token_a.clone(),
                diff: BigInt::from(-200),
            },
            BalanceDiff {
                asset_id: token_b.clone(),
                diff: BigInt::from(150),
            },
        ];

        let swap = SwapMapper::map_swap(&balance_diffs, &fee, &native_asset, Some(SwapProvider::UniswapV3)).unwrap();

        assert_eq!(swap.from.asset_id, token_a);
        assert_eq!(swap.from.value, BigUint::from(200u64));
        assert_eq!(swap.to.asset_id, token_b);
        assert_eq!(swap.to.value, BigUint::from(150u64));
    }

    #[test]
    fn test_not_a_swap_same_direction() {
        let native_asset = AssetId::from_chain(Chain::Ethereum);
        let token_asset = AssetId::from_token(Chain::Ethereum, "0x123");
        let fee = BigUint::from(1000u32);

        let balance_diffs = vec![
            BalanceDiff {
                asset_id: native_asset.clone(),
                diff: BigInt::from(5000),
            },
            BalanceDiff {
                asset_id: token_asset,
                diff: BigInt::from(100),
            },
        ];

        let swap = SwapMapper::map_swap(&balance_diffs, &fee, &native_asset, Some(SwapProvider::UniswapV3));

        assert!(swap.is_none());
    }

    #[test]
    fn test_not_a_swap_wrong_count() {
        let native_asset = AssetId::from_chain(Chain::Ethereum);
        let fee = BigUint::from(1000u32);

        let balance_diffs = vec![BalanceDiff {
            asset_id: native_asset.clone(),
            diff: BigInt::from(-5000),
        }];

        let swap = SwapMapper::map_swap(&balance_diffs, &fee, &native_asset, Some(SwapProvider::UniswapV3));

        assert!(swap.is_none());
    }

    #[test]
    fn test_swap_detection_with_zero_diffs() {
        let native_asset = AssetId::from_chain(Chain::Ethereum);
        let token_asset = AssetId::from_token(Chain::Ethereum, "0x123");
        let fee = BigUint::from(1000u32);

        let balance_diffs = vec![
            BalanceDiff {
                asset_id: native_asset.clone(),
                diff: BigInt::from(-5000),
            },
            BalanceDiff {
                asset_id: token_asset.clone(),
                diff: BigInt::from(100),
            },
            BalanceDiff {
                asset_id: AssetId::from_token(Chain::Ethereum, "0x789"),
                diff: BigInt::from(0),
            },
        ];

        let swap = SwapMapper::map_swap(&balance_diffs, &fee, &native_asset, Some(SwapProvider::UniswapV3)).unwrap();

        assert_eq!(swap.from.asset_id, native_asset);
        assert_eq!(swap.to.asset_id, token_asset);
    }
}
