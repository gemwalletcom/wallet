use num_bigint::BigInt;
use primitives::{AssetId, AssetSubtype, Chain, FeeOption, FeePriority, FeeRate, GasPriceType, SOLANA_PRIORITY_FEE_SCALE, SolanaTokenProgramId, StakeType, SwapQuoteDataType, TransactionFee, TransactionInputType};
use std::collections::HashMap;

use crate::{
    constants::{DEFAULT_GAS_LIMIT, DEFAULT_SWAP_GAS_LIMIT, STAKE_ACCOUNT_RENT, STATIC_BASE_FEE},
    models::{TokenAccountInfo, ValueResult, prioritization_fee::SolanaPrioritizationFee},
    transaction::opens_and_closes,
    try_decode_transaction,
    wrapped_sol::wrapped_sol_account,
};

const PRIORITY_FEE_DIVISOR: i64 = 2;

pub fn calculate_transaction_fee(input_type: &TransactionInputType, gas_price_type: &GasPriceType, recipient_token_address: Option<String>, token_program: Option<&SolanaTokenProgramId>) -> TransactionFee {
    let mut options = HashMap::new();
    if recipient_token_address.is_none()
        && let Some((_, program)) = recipient_token(input_type, token_program)
    {
        options.insert(FeeOption::TokenAccountCreation, BigInt::from(program.account_rent()));
    }
    if let TransactionInputType::Stake { stake_type: StakeType::Stake(_), .. } = input_type {
        options.insert(FeeOption::TokenAccountCreation, BigInt::from(STAKE_ACCOUNT_RENT));
    }
    if let Some(rent) = wrapped_sol_account_rent(input_type) {
        options.insert(FeeOption::Reserve, BigInt::from(rent));
    }
    TransactionFee::new_gas_price_type(gas_price_type.clone(), gas_price_type.total_fee(), get_gas_limit(input_type), options, AssetId::from_chain(Chain::Solana))
}

pub(crate) fn map_token_account_address(accounts: ValueResult<Vec<TokenAccountInfo>>) -> Option<String> {
    accounts.value.into_iter().next().map(|account| account.pubkey)
}

pub(crate) fn recipient_token<'a>(input_type: &'a TransactionInputType, token_program: Option<&SolanaTokenProgramId>) -> Option<(&'a str, SolanaTokenProgramId)> {
    match input_type {
        TransactionInputType::TransferNft { nft_asset, .. } => token_program.map(|program| (nft_asset.token_id.as_str(), program.clone())),
        TransactionInputType::Swap { from_asset, swap_data, .. } if swap_data.data.data_type == SwapQuoteDataType::Transfer => from_asset.id.token_id.as_deref().zip(SolanaTokenProgramId::from_asset_type(&from_asset.asset_type)),
        _ => {
            let recipient = input_type.get_recipient_asset();
            match recipient.chain() {
                Chain::Solana => recipient.id.token_id.as_deref().zip(SolanaTokenProgramId::from_asset_type(&recipient.asset_type)),
                _ => None,
            }
        }
    }
}

fn wrapped_sol_account_rent(input_type: &TransactionInputType) -> Option<u64> {
    let transaction = try_decode_transaction(&input_type.get_swap_data().ok()?.data.data)?;
    let account = wrapped_sol_account(transaction.account_keys().first()?).ok()?;
    opens_and_closes(&transaction, &account).then(|| SolanaTokenProgramId::Token.account_rent())
}

fn get_gas_limit(input_type: &TransactionInputType) -> BigInt {
    match input_type {
        TransactionInputType::Transfer { .. }
        | TransactionInputType::Withdrawal { .. }
        | TransactionInputType::Deposit { .. }
        | TransactionInputType::TransferNft { .. }
        | TransactionInputType::Account { .. }
        | TransactionInputType::TokenApprove { .. }
        | TransactionInputType::Generic { .. }
        | TransactionInputType::Payment { .. }
        | TransactionInputType::Perpetual { .. }
        | TransactionInputType::Earn { .. } => BigInt::from(DEFAULT_GAS_LIMIT),
        TransactionInputType::Swap { swap_data, .. } => swap_data.data.gas_limit.as_ref().and_then(|x| x.parse::<u64>().ok()).map(BigInt::from).unwrap_or_else(|| BigInt::from(DEFAULT_SWAP_GAS_LIMIT)),
        TransactionInputType::Stake { .. } => BigInt::from(DEFAULT_GAS_LIMIT),
    }
}

fn get_multiple_of(input_type: &TransactionInputType) -> i64 {
    match input_type {
        TransactionInputType::Transfer { asset }
        | TransactionInputType::Withdrawal { asset }
        | TransactionInputType::Deposit { asset }
        | TransactionInputType::TransferNft { asset, .. }
        | TransactionInputType::Account { asset, .. }
        | TransactionInputType::TokenApprove { asset, .. }
        | TransactionInputType::Generic { asset, .. }
        | TransactionInputType::Payment { asset, .. }
        | TransactionInputType::Perpetual { asset, .. }
        | TransactionInputType::Earn { asset, .. } => match &asset.id.token_subtype() {
            AssetSubtype::NATIVE => 12_500,
            AssetSubtype::TOKEN => 25_000,
        },
        TransactionInputType::Stake { .. } => 12_500,
        TransactionInputType::Swap { .. } => 50_000,
    }
}

fn round_up_to_multiple(value: i64, multiple: i64) -> i64 {
    ((value + multiple - 1) / multiple) * multiple
}

pub fn calculate_fee_rates(input_type: &TransactionInputType, prioritization_fees: &[SolanaPrioritizationFee]) -> Vec<FeeRate> {
    let mut fees: Vec<i64> = prioritization_fees.iter().map(|f| f.prioritization_fee).collect();
    fees.sort_by(|a, b| b.cmp(a));
    fees.truncate(5);

    let multiple_of = get_multiple_of(input_type);
    let static_base_fee = BigInt::from(STATIC_BASE_FEE);

    let total_priority_base = if fees.is_empty() {
        BigInt::from(multiple_of)
    } else {
        let average = fees.iter().sum::<i64>() / fees.len() as i64 / PRIORITY_FEE_DIVISOR;
        BigInt::from(std::cmp::max(round_up_to_multiple(average, multiple_of), multiple_of))
    };

    let gas_limit = get_gas_limit(input_type);

    [FeePriority::Normal, FeePriority::Fast]
        .iter()
        .map(|priority| {
            let total_priority = match priority {
                FeePriority::Normal => total_priority_base.clone(),
                FeePriority::Fast => &total_priority_base * 3,
            };

            let priority_fee = (total_priority.clone() * gas_limit.clone()) / BigInt::from(SOLANA_PRIORITY_FEE_SCALE);
            let unit_price = total_priority;

            FeeRate::new(*priority, GasPriceType::solana(static_base_fee.clone(), priority_fee, unit_price))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BLOCKHASH_SET_AT_SIGNING, Instruction, Pubkey,
        associated_token::{create_associated_token_account_idempotent, create_associated_token_account_idempotent_with_address},
        encode_v0_transaction,
        instructions::program_ids::token_program,
        wrapped_sol::{unwrap_instruction, wrap_instructions, wrapped_sol_mint},
    };
    use primitives::swap::SwapData;
    use primitives::testkit::json_rpc::load_json_rpc_result;
    use primitives::{Asset, AssetId, AssetType, Chain, DelegationValidator, NFTAsset, StakeType, SwapProvider, asset_constants::SOLANA_USDC_ASSET_ID};

    #[test]
    fn test_wrapped_sol_account_rent() {
        let owner = Pubkey::from_base58("Hozo7TadHq6PMMiGLGNvgk79Hvj5VTAM7Ny2bamQ2m8q").unwrap();
        let swap = |instructions: Vec<Instruction>| TransactionInputType::Swap {
            from_asset: Asset::mock_spl_token(),
            to_asset: Asset::mock_spl_token_2022(),
            swap_data: SwapData::mock_with_provider_data(SwapProvider::Jupiter, &encode_v0_transaction(owner, BLOCKHASH_SET_AT_SIGNING, &instructions, &[]).unwrap(), None),
        };
        let through_sol = swap(vec![
            create_associated_token_account_idempotent_with_address(&owner, &wrapped_sol_account(&owner).unwrap(), &owner, &wrapped_sol_mint(), &token_program()),
            unwrap_instruction(&owner).unwrap(),
        ]);
        let deposit = TransactionInputType::Swap {
            from_asset: Asset::mock_spl_token(),
            to_asset: Asset::from_chain(Chain::Ethereum),
            swap_data: SwapData::mock_transfer(SwapProvider::NearIntents, "1", "1", "deposit"),
        };

        assert_eq!(wrapped_sol_account_rent(&through_sol), Some(754_475));
        assert_eq!(wrapped_sol_account_rent(&swap([wrap_instructions(&owner, 1_000).unwrap(), vec![unwrap_instruction(&owner).unwrap()]].concat())), Some(754_475));
        assert_eq!(wrapped_sol_account_rent(&swap(wrap_instructions(&owner, 1_000).unwrap())), None, "an account left open keeps its rent, so it is not held back");
        assert_eq!(
            wrapped_sol_account_rent(&swap(vec![unwrap_instruction(&owner).unwrap()])),
            None,
            "closing an account the wallet already holds needs nothing held"
        );
        assert_eq!(
            wrapped_sol_account_rent(&swap(vec![create_associated_token_account_idempotent(&owner, &owner, &Pubkey::new([3; 32]), &token_program()).unwrap()])),
            None
        );
        assert_eq!(wrapped_sol_account_rent(&deposit), None);

        let fee = calculate_transaction_fee(&through_sol, &GasPriceType::solana(5_000, 0, 0), Some("token account".to_string()), None);
        assert_eq!(fee.reserve(), BigInt::from(754_475));
    }

    #[test]
    fn test_map_token_account_address() {
        let accounts = load_json_rpc_result::<ValueResult<Vec<TokenAccountInfo>>>(include_str!("../../testdata/token_accounts_token_program.json"));

        assert_eq!(map_token_account_address(accounts), Some("8FfxVzDniioMAEaKtYWd1eF1zdoYCtD9aSPsVdbhmvu".to_string()));
        assert_eq!(map_token_account_address(ValueResult { value: vec![] }), None);
    }

    #[test]
    fn test_calculate_transaction_fee() {
        let gas_price_type = GasPriceType::eip1559(BigInt::from(5000u64), BigInt::from(15000u64));
        let input_type = TransactionInputType::Transfer {
            asset: Asset {
                id: AssetId::from_chain(Chain::Solana),
                name: "SOL".to_string(),
                symbol: "SOL".to_string(),
                decimals: 9,
                asset_type: AssetType::NATIVE,
            },
        };

        let fee = calculate_transaction_fee(&input_type, &gas_price_type, None, None);

        assert_eq!(fee.fee, BigInt::from(20_000u64));
        assert_eq!(fee.gas_price_type.gas_price(), BigInt::from(5000u64));
        assert_eq!(fee.gas_price_type.priority_fee(), BigInt::from(15000u64));
        assert_eq!(fee.gas_limit, BigInt::from(100_000u64));
        assert!(fee.options.is_empty());
    }

    #[test]
    fn test_calculate_transaction_fee_swap() {
        let gas_price_type = GasPriceType::solana(5000u64, 30000u64, 100u64);
        let input_type = TransactionInputType::Swap {
            from_asset: Asset::mock_sol(),
            to_asset: Asset::mock_spl_token(),
            swap_data: SwapData::mock_with_provider_data(SwapProvider::Jupiter, "0x", None),
        };

        let fee = calculate_transaction_fee(&input_type, &gas_price_type, Some("recipient_token_address".to_string()), None);

        assert_eq!(fee.fee, BigInt::from(35_000u64));
        assert_eq!(fee.gas_limit, BigInt::from(DEFAULT_SWAP_GAS_LIMIT));
    }

    #[test]
    fn test_calculate_transaction_fee_swap_with_provider_gas_limit() {
        let gas_price_type = GasPriceType::solana(5000u64, 30000u64, 100u64);
        let input_type = TransactionInputType::Swap {
            from_asset: Asset::mock_sol(),
            to_asset: Asset::mock_spl_token(),
            swap_data: SwapData::mock_with_provider_data(SwapProvider::Okx, "0x", Some("550000")),
        };

        let fee = calculate_transaction_fee(&input_type, &gas_price_type, Some("recipient_token_address".to_string()), None);

        assert_eq!(fee.gas_limit, BigInt::from(550_000u64));
    }

    #[test]
    fn test_calculate_transaction_fee_cross_chain_swap_without_token_creation() {
        let gas_price_type = GasPriceType::eip1559(BigInt::from(5000u64), BigInt::from(15000u64));
        let input_type = TransactionInputType::Swap {
            from_asset: Asset::mock_spl_token(),
            to_asset: Asset::mock_ethereum_usdc(),
            swap_data: SwapData::mock_with_provider(SwapProvider::Jupiter),
        };

        let fee = calculate_transaction_fee(&input_type, &gas_price_type, None, None);

        assert!(!fee.options.contains_key(&FeeOption::TokenAccountCreation));
    }

    #[test]
    fn test_calculate_transaction_fee_transfer_swap_deposit_token_account() {
        let gas_price_type = GasPriceType::solana(5000u64, 21000u64, 100u64);
        let input_type = TransactionInputType::Swap {
            from_asset: Asset::mock_spl_token(),
            to_asset: Asset::mock_btc(),
            swap_data: SwapData::mock_transfer(SwapProvider::NearIntents, "75000000", "1", "HzfiSLqX11khGecEXTqjfEJpgbaHYUrL6DM94xnDC4Dj"),
        };

        let fee = calculate_transaction_fee(&input_type, &gas_price_type, None, Some(&SolanaTokenProgramId::Token));
        assert_eq!(fee.options.get(&FeeOption::TokenAccountCreation), Some(&BigInt::from(754_475u64)));
        assert_eq!(fee.fee, BigInt::from(780_475u64));

        let fee = calculate_transaction_fee(&input_type, &gas_price_type, Some("deposit_token_address".to_string()), Some(&SolanaTokenProgramId::Token));
        assert!(fee.options.is_empty());
    }

    #[test]
    fn test_calculate_fee_rates() {
        let fees = vec![SolanaPrioritizationFee { prioritization_fee: 25_000 }];
        let input_type = TransactionInputType::Transfer {
            asset: Asset {
                id: AssetId::from_chain(Chain::Solana),
                name: "SOL".to_string(),
                symbol: "SOL".to_string(),
                decimals: 9,
                asset_type: AssetType::NATIVE,
            },
        };

        let rates = calculate_fee_rates(&input_type, &fees);

        assert_eq!(rates.len(), 2);

        for rate in &rates {
            assert_eq!(rate.gas_price_type.gas_price(), BigInt::from(5000u64));
        }

        assert_eq!(rates[0].priority, FeePriority::Normal);
        assert_eq!(rates[0].gas_price_type.priority_fee(), BigInt::from(1_250));
        assert_eq!(rates[0].gas_price_type.unit_price(), BigInt::from(12_500));

        assert_eq!(rates[1].priority, FeePriority::Fast);
        assert_eq!(rates[1].gas_price_type.priority_fee(), BigInt::from(3_750));
        assert_eq!(rates[1].gas_price_type.unit_price(), BigInt::from(37_500));
    }

    #[test]
    fn test_calculate_fee_rates_empty_fees() {
        let fees = vec![];
        let input_type = TransactionInputType::Transfer {
            asset: Asset {
                id: AssetId::from_chain(Chain::Solana),
                name: "SOL".to_string(),
                symbol: "SOL".to_string(),
                decimals: 9,
                asset_type: AssetType::NATIVE,
            },
        };

        let rates = calculate_fee_rates(&input_type, &fees);

        assert_eq!(rates.len(), 2);
        assert_eq!(rates[0].gas_price_type.priority_fee(), BigInt::from(1_250u64));
        assert_eq!(rates[1].gas_price_type.priority_fee(), BigInt::from(3_750u64));
    }

    #[test]
    fn test_calculate_fee_rates_spl_token() {
        let fees = vec![SolanaPrioritizationFee { prioritization_fee: 80_000 }];
        let input_type = TransactionInputType::Transfer {
            asset: Asset {
                id: AssetId::from_chain(Chain::Solana),
                name: "USDC".to_string(),
                symbol: "USDC".to_string(),
                decimals: 6,
                asset_type: AssetType::SPL,
            },
        };

        let rates = calculate_fee_rates(&input_type, &fees);
        assert_eq!(rates.len(), 2);

        assert_eq!(rates[0].gas_price_type.priority_fee(), BigInt::from(5_000u64));
        assert_eq!(rates[1].gas_price_type.priority_fee(), BigInt::from(15_000u64));
    }

    #[test]
    fn test_calculate_fee_rates_swap() {
        let fees = vec![SolanaPrioritizationFee { prioritization_fee: 150_000 }];
        let input_type = TransactionInputType::Swap {
            from_asset: Asset::mock_sol(),
            to_asset: Asset::mock_spl_token(),
            swap_data: SwapData::mock_with_provider_data(SwapProvider::Jupiter, "0x", None),
        };

        let rates = calculate_fee_rates(&input_type, &fees);
        assert_eq!(rates.len(), 2);

        assert_eq!(rates[0].gas_price_type.priority_fee(), BigInt::from(42_000u64));
        assert_eq!(rates[1].gas_price_type.priority_fee(), BigInt::from(126_000u64));
    }

    #[test]
    fn test_calculate_fee_rates_multiple_fees() {
        let fees = vec![
            SolanaPrioritizationFee { prioritization_fee: 200_000 },
            SolanaPrioritizationFee { prioritization_fee: 150_000 },
            SolanaPrioritizationFee { prioritization_fee: 175_000 },
            SolanaPrioritizationFee { prioritization_fee: 125_000 },
            SolanaPrioritizationFee { prioritization_fee: 225_000 },
            SolanaPrioritizationFee { prioritization_fee: 100_000 },
        ];
        let input_type = TransactionInputType::Transfer {
            asset: Asset {
                id: AssetId::from_chain(Chain::Solana),
                name: "SOL".to_string(),
                symbol: "SOL".to_string(),
                decimals: 9,
                asset_type: AssetType::NATIVE,
            },
        };

        let rates = calculate_fee_rates(&input_type, &fees);
        assert_eq!(rates.len(), 2);

        assert_eq!(rates[0].gas_price_type.priority_fee(), BigInt::from(8_750u64));
        assert_eq!(rates[1].gas_price_type.priority_fee(), BigInt::from(26_250u64));
    }

    #[test]
    fn test_native_transfer_fee_rates_halve_the_sampled_priority() {
        let fees = vec![SolanaPrioritizationFee { prioritization_fee: 150_000 }];
        let input_type = TransactionInputType::Transfer {
            asset: Asset {
                id: AssetId::from_chain(Chain::Solana),
                name: "SOL".to_string(),
                symbol: "SOL".to_string(),
                decimals: 9,
                asset_type: AssetType::NATIVE,
            },
        };

        let rates = calculate_fee_rates(&input_type, &fees);

        assert_eq!(rates[0].gas_price_type.priority_fee(), BigInt::from(7_500));
        assert_eq!(rates[1].gas_price_type.priority_fee(), BigInt::from(22_500));
    }

    #[test]
    fn test_calculate_transaction_fee_token_recipient_exists() {
        let gas_price_type = GasPriceType::eip1559(BigInt::from(5000u64), BigInt::from(15000u64));
        let asset = Asset {
            id: SOLANA_USDC_ASSET_ID.clone(),
            name: "USDC".to_string(),
            symbol: "USDC".to_string(),
            decimals: 6,
            asset_type: AssetType::SPL,
        };
        let input_type = TransactionInputType::Transfer { asset };

        let fee = calculate_transaction_fee(&input_type, &gas_price_type, Some("recipient_token_address".to_string()), None);

        assert_eq!(fee.fee, BigInt::from(20_000u64));
        assert!(fee.options.is_empty());
    }

    #[test]
    fn test_calculate_transaction_fee_nft_recipient_new() {
        let gas_price_type = GasPriceType::eip1559(BigInt::from(5000u64), BigInt::from(15000u64));
        let input_type = TransactionInputType::TransferNft {
            asset: Asset::from_chain(Chain::Solana),
            nft_asset: NFTAsset::mock_solana("mint", "collection"),
        };

        let spl = calculate_transaction_fee(&input_type, &gas_price_type, None, Some(&SolanaTokenProgramId::Token));
        let existing = calculate_transaction_fee(&input_type, &gas_price_type, Some("recipient_token_address".to_string()), Some(&SolanaTokenProgramId::Token));
        let core = calculate_transaction_fee(&input_type, &gas_price_type, None, None);

        assert_eq!(spl.options[&FeeOption::TokenAccountCreation], BigInt::from(754_475u64));
        assert!(existing.options.is_empty());
        assert!(core.options.is_empty());
    }

    #[test]
    fn test_calculate_transaction_fee_token_recipient_new() {
        let gas_price_type = GasPriceType::eip1559(BigInt::from(5000u64), BigInt::from(15000u64));
        let asset = Asset {
            id: SOLANA_USDC_ASSET_ID.clone(),
            name: "USDC".to_string(),
            symbol: "USDC".to_string(),
            decimals: 6,
            asset_type: AssetType::SPL,
        };
        let input_type = TransactionInputType::Transfer { asset };

        let fee = calculate_transaction_fee(&input_type, &gas_price_type, None, None);

        assert_eq!(fee.fee, BigInt::from(774_475u64));
        assert_eq!(fee.options.len(), 1);
        assert!(fee.options.contains_key(&FeeOption::TokenAccountCreation));
        assert_eq!(fee.options[&FeeOption::TokenAccountCreation], BigInt::from(754_475u64));
    }

    #[test]
    fn test_calculate_transaction_fee_token_2022_recipient_new() {
        let gas_price_type = GasPriceType::solana(5000u64, 21000u64, 100u64);
        let rent = |input_type: &TransactionInputType, token_program| calculate_transaction_fee(input_type, &gas_price_type, None, token_program).options.get(&FeeOption::TokenAccountCreation).cloned();

        let transfer = TransactionInputType::Transfer { asset: Asset::mock_spl_token_2022() };
        let deposit = TransactionInputType::Swap {
            from_asset: Asset::mock_spl_token_2022(),
            to_asset: Asset::mock_btc(),
            swap_data: SwapData::mock_transfer(SwapProvider::NearIntents, "75000000", "1", "HzfiSLqX11khGecEXTqjfEJpgbaHYUrL6DM94xnDC4Dj"),
        };
        let swap_into_token_2022 = TransactionInputType::Swap {
            from_asset: Asset::mock_spl_token(),
            to_asset: Asset::mock_spl_token_2022(),
            swap_data: SwapData::mock_with_provider(SwapProvider::Jupiter),
        };
        let swap_into_token = TransactionInputType::Swap {
            from_asset: Asset::mock_spl_token_2022(),
            to_asset: Asset::mock_spl_token(),
            swap_data: SwapData::mock_with_provider(SwapProvider::Jupiter),
        };

        assert_eq!(rent(&transfer, Some(&SolanaTokenProgramId::Token2022)), Some(BigInt::from(831_725u64)));
        assert_eq!(rent(&deposit, Some(&SolanaTokenProgramId::Token2022)), Some(BigInt::from(831_725u64)));
        assert_eq!(rent(&swap_into_token_2022, Some(&SolanaTokenProgramId::Token)), Some(BigInt::from(831_725u64)));
        assert_eq!(rent(&swap_into_token, Some(&SolanaTokenProgramId::Token2022)), Some(BigInt::from(754_475u64)));
    }

    #[test]
    fn test_calculate_transaction_fee_stake_delegate() {
        let gas_price_type = GasPriceType::solana(5_000u64, 2_500u64, 25_000u64);
        let validator = DelegationValidator::stake(Chain::Solana, "validator".to_string(), "validator".to_string(), true, 0.0, 0.0);
        let input_type = TransactionInputType::Stake {
            asset: Asset::mock_sol(),
            stake_type: StakeType::Stake(validator),
        };

        let fee = calculate_transaction_fee(&input_type, &gas_price_type, None, None);

        assert_eq!(fee.fee, BigInt::from(852_100u64));
        assert_eq!(fee.options, HashMap::from([(FeeOption::TokenAccountCreation, BigInt::from(844_600u64))]));
    }
}
