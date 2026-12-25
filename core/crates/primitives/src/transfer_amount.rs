use crate::{AssetId, AssetType, Chain, EarnType, StakeType, SwapProvider, TransactionInputType};
use num_bigint::BigInt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferAmount {
    pub value: BigInt,
    pub network_fee: BigInt,
    pub is_max_amount: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransferAmountError {
    InsufficientBalance { asset_id: AssetId, required: BigInt, available: BigInt },
    InsufficientNetworkFee { asset_id: AssetId, required: BigInt, available: BigInt },
    MinimumAccountBalanceTooLow { asset_id: AssetId, required: BigInt, available: BigInt },
    DestinationAccountActivation { asset_id: AssetId, required: BigInt, value: BigInt },
    BelowSwapMinimum { asset_id: AssetId, provider: SwapProvider, minimum: BigInt, value: BigInt },
}

impl std::fmt::Display for TransferAmountError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InsufficientBalance { asset_id, required, available } => {
                write!(f, "insufficient {} balance: required {}, available {}", asset_id, required, available)
            }
            Self::InsufficientNetworkFee { asset_id, required, available } => {
                write!(f, "insufficient {} network fee balance: required {}, available {}", asset_id, required, available)
            }
            Self::MinimumAccountBalanceTooLow { asset_id, required, available } => {
                write!(f, "{} account balance below minimum: required {}, remaining {}", asset_id, required, available)
            }
            Self::DestinationAccountActivation { asset_id, required, value } => {
                write!(f, "{asset_id} destination activation below minimum: required {required}, value {value}")
            }
            Self::BelowSwapMinimum { asset_id, provider, minimum, value } => {
                write!(f, "{} amount {} is below the {} minimum {}", asset_id, value, provider.name(), minimum)
            }
        }
    }
}

impl std::error::Error for TransferAmountError {}

impl TransferAmountError {
    fn insufficient_balance(asset_id: &AssetId, required: BigInt, available: BigInt) -> Self {
        Self::InsufficientBalance {
            asset_id: asset_id.clone(),
            required,
            available,
        }
    }

    fn insufficient_network_fee(asset_id: &AssetId, required: BigInt, available: BigInt) -> Self {
        Self::InsufficientNetworkFee {
            asset_id: asset_id.clone(),
            required,
            available,
        }
    }

    fn minimum_account_balance_too_low(asset_id: &AssetId, required: BigInt, available: BigInt) -> Self {
        Self::MinimumAccountBalanceTooLow {
            asset_id: asset_id.clone(),
            required,
            available,
        }
    }

    fn destination_account_activation(asset_id: &AssetId, required: BigInt, value: BigInt) -> Self {
        Self::DestinationAccountActivation { asset_id: asset_id.clone(), required, value }
    }
}

#[derive(Debug, Clone)]
pub struct TransferAmountInput {
    pub input_type: TransactionInputType,
    pub value: BigInt,
    pub available_value: BigInt,
    pub fee_asset: AssetId,
    pub fee_asset_balance: BigInt,
    pub fee: BigInt,
    pub is_max_amount: bool,
    pub destination_account_exists: Option<bool>,
    pub reserve: BigInt,
}

impl TransactionInputType {
    pub fn spends_balance(&self) -> bool {
        match self {
            Self::Transfer { .. } | Self::Withdrawal { .. } | Self::Deposit { .. } | Self::Swap { .. } | Self::Generic { .. } | Self::Payment { .. } => true,
            Self::Stake { stake_type, .. } => match stake_type {
                StakeType::Stake(_) | StakeType::Freeze(_) => true,
                StakeType::Unstake(_) | StakeType::Unfreeze(_) | StakeType::Redelegate(_) | StakeType::Rewards(_) | StakeType::Withdraw(_) => false,
            },
            Self::Earn { earn_type, .. } => match earn_type {
                EarnType::Deposit(_) => true,
                EarnType::Withdraw(_) => false,
            },
            Self::Perpetual { .. } | Self::TokenApprove { .. } | Self::Account { .. } | Self::TransferNft { .. } => false,
        }
    }

    fn returns_asset(&self, asset_id: &AssetId) -> bool {
        match self {
            Self::Swap { to_asset, .. } => &to_asset.id == asset_id,
            Self::Stake { asset, stake_type } => match stake_type {
                StakeType::Withdraw(_) | StakeType::Rewards(_) => &asset.id == asset_id,
                StakeType::Stake(_) | StakeType::Unstake(_) | StakeType::Redelegate(_) | StakeType::Freeze(_) | StakeType::Unfreeze(_) => false,
            },
            Self::Earn { asset, earn_type, .. } => match earn_type {
                EarnType::Withdraw(_) => &asset.id == asset_id,
                EarnType::Deposit(_) => false,
            },
            Self::Transfer { .. } | Self::Withdrawal { .. } | Self::Deposit { .. } | Self::Generic { .. } | Self::Payment { .. } | Self::Perpetual { .. } | Self::TokenApprove { .. } | Self::Account { .. } | Self::TransferNft { .. } => {
                false
            }
        }
    }

    pub fn spends_frozen_balance(&self) -> bool {
        match self {
            Self::Stake { asset, stake_type } => match stake_type {
                StakeType::Stake(_) => asset.chain().stake_config().is_some_and(|config| config.uses_freeze),
                StakeType::Unstake(_) | StakeType::Redelegate(_) | StakeType::Rewards(_) | StakeType::Withdraw(_) | StakeType::Freeze(_) | StakeType::Unfreeze(_) => false,
            },
            Self::Transfer { .. }
            | Self::Withdrawal { .. }
            | Self::Deposit { .. }
            | Self::Swap { .. }
            | Self::Generic { .. }
            | Self::Payment { .. }
            | Self::Earn { .. }
            | Self::Perpetual { .. }
            | Self::TokenApprove { .. }
            | Self::Account { .. }
            | Self::TransferNft { .. } => false,
        }
    }
}

impl TransferAmountInput {
    pub fn calculate(&self) -> Result<TransferAmount, TransferAmountError> {
        let input_type = self.input_type.clone().swap_deposit_as_transfer();
        let asset = input_type.get_asset();
        let spends_balance = input_type.spends_balance();
        let should_deduct_fee = spends_balance && !input_type.spends_frozen_balance() && asset.id == self.fee_asset;
        let is_contract_swap = input_type.get_swap_data().is_ok();

        let value = match self.is_max_amount && should_deduct_fee && !is_contract_swap {
            true => self.value.clone().min(&self.available_value - &self.fee - &self.reserve),
            false => self.value.clone(),
        };
        let required = match (spends_balance, should_deduct_fee) {
            (false, _) => BigInt::ZERO,
            (true, false) => value.clone(),
            (true, true) => &value + &self.fee,
        };
        let should_skip_fee_check = match (asset.chain(), &input_type) {
            (Chain::HyperCore, TransactionInputType::Swap { .. }) => true,
            (Chain::HyperCore, _) => !spends_balance,
            _ => false,
        };
        let chain_minimum = asset.chain().minimum_account_balance().map(BigInt::from).unwrap_or_default();
        let minimum_account_balance = match (asset.asset_type == AssetType::NATIVE && spends_balance, self.is_max_amount) {
            (false, _) => None,
            (true, true) => Some(self.reserve.clone()),
            (true, false) => Some(chain_minimum.clone().max(self.reserve.clone())),
        }
        .filter(|minimum| *minimum > BigInt::ZERO);
        let remaining_balance = &self.available_value - &required;

        if required > self.available_value {
            return match &minimum_account_balance {
                Some(minimum) if value <= self.available_value => Err(TransferAmountError::minimum_account_balance_too_low(&asset.id, minimum.clone(), remaining_balance)),
                _ => Err(TransferAmountError::insufficient_balance(&asset.id, required, self.available_value.clone())),
            };
        }

        if self.fee_asset_balance < self.fee && !should_skip_fee_check {
            return Err(TransferAmountError::insufficient_network_fee(&self.fee_asset, self.fee.clone(), self.fee_asset_balance.clone()));
        }

        if let Some(minimum) = &minimum_account_balance
            && remaining_balance < *minimum
        {
            return Err(TransferAmountError::minimum_account_balance_too_low(&asset.id, minimum.clone(), remaining_balance));
        }

        let remaining_fee_asset_balance = &self.fee_asset_balance - &self.fee;
        let fee_asset_minimum = match input_type.returns_asset(&self.fee_asset) {
            true => BigInt::ZERO,
            false => chain_minimum,
        }
        .max(self.reserve.clone());
        if fee_asset_minimum > BigInt::ZERO && !(spends_balance && asset.id == self.fee_asset) && remaining_fee_asset_balance < fee_asset_minimum {
            return Err(TransferAmountError::minimum_account_balance_too_low(&self.fee_asset, fee_asset_minimum, remaining_fee_asset_balance));
        }

        if let Some(minimum) = asset.chain().account_activation_fee().map(BigInt::from)
            && self.destination_account_exists == Some(false)
            && asset.asset_type == AssetType::NATIVE
            && matches!(input_type, TransactionInputType::Transfer { .. } | TransactionInputType::Payment { .. })
            && value < minimum
        {
            return Err(TransferAmountError::destination_account_activation(&asset.id, minimum, value));
        }

        if let Ok(swap_data) = self.input_type.get_swap_data()
            && let Some(minimum) = swap_data.quote.min_from_value.clone().map(BigInt::from)
            && value < minimum
        {
            return Err(TransferAmountError::BelowSwapMinimum {
                asset_id: asset.id.clone(),
                provider: swap_data.quote.provider_data.provider,
                minimum,
                value,
            });
        }

        Ok(TransferAmount {
            value,
            network_fee: self.fee.clone(),
            is_max_amount: self.is_max_amount,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AccountDataType, Asset, ContractCallData, Delegation, DelegationValidator, PerpetualConfirmData, PerpetualDirection, PerpetualType, Resource, SwapProvider,
        known_assets::{HYPERCORE_HYPE, HYPERCORE_SPOT_USDC},
        nft::NFTAsset,
        swap::{ApprovalData, SwapData},
    };

    const SOLANA_MINIMUM_ACCOUNT_BALANCE: u64 = 329_600;
    const FEE: u64 = 5_000;

    #[test]
    fn test_spends_balance() {
        let asset = Asset::mock_sol();

        let spending = [
            TransactionInputType::Transfer { asset: asset.clone() },
            TransactionInputType::Deposit { asset: asset.clone() },
            TransactionInputType::Stake {
                asset: asset.clone(),
                stake_type: StakeType::Stake(DelegationValidator::mock()),
            },
            TransactionInputType::Stake {
                asset: asset.clone(),
                stake_type: StakeType::Freeze(Resource::Bandwidth),
            },
        ];
        for input_type in spending {
            assert!(input_type.spends_balance(), "{:?} must spend the sender balance", input_type.transaction_type());
        }

        let non_spending = [
            TransactionInputType::Stake {
                asset: asset.clone(),
                stake_type: StakeType::Unstake(Delegation::mock()),
            },
            TransactionInputType::Stake {
                asset: asset.clone(),
                stake_type: StakeType::Withdraw(Delegation::mock()),
            },
            TransactionInputType::Stake {
                asset: asset.clone(),
                stake_type: StakeType::Rewards(vec![DelegationValidator::mock()]),
            },
            TransactionInputType::Stake {
                asset: asset.clone(),
                stake_type: StakeType::Unfreeze(Resource::Bandwidth),
            },
            TransactionInputType::TokenApprove {
                asset: Asset::mock_spl_token(),
                approval_data: ApprovalData::mock(),
            },
            TransactionInputType::Account {
                asset: asset.clone(),
                account_type: AccountDataType::Activate,
            },
            TransactionInputType::TransferNft {
                asset: asset.clone(),
                nft_asset: NFTAsset::mock(),
            },
            TransactionInputType::Perpetual {
                asset: asset.clone(),
                perpetual_type: PerpetualType::Open {
                    data: PerpetualConfirmData::mock(PerpetualDirection::Long, 0, None, None),
                },
            },
            TransactionInputType::Perpetual {
                asset,
                perpetual_type: PerpetualType::Close {
                    data: PerpetualConfirmData::mock(PerpetualDirection::Long, 0, None, None),
                },
            },
        ];
        for input_type in non_spending {
            assert!(!input_type.spends_balance(), "{:?} must not spend the sender balance", input_type.transaction_type());
        }
    }

    #[test]
    fn test_returns_asset() {
        let sol = Asset::mock_sol();
        let stake = |stake_type| TransactionInputType::Stake { asset: sol.clone(), stake_type };
        let earn = |earn_type| TransactionInputType::Earn {
            asset: sol.clone(),
            earn_type,
            data: ContractCallData::mock(),
        };
        let swap_into_sol = TransactionInputType::Swap {
            from_asset: Asset::mock_spl_token(),
            to_asset: sol.clone(),
            swap_data: SwapData::mock(),
        };

        assert!(swap_into_sol.returns_asset(&sol.id));
        assert!(stake(StakeType::Withdraw(Delegation::mock())).returns_asset(&sol.id));
        assert!(stake(StakeType::Rewards(vec![])).returns_asset(&sol.id));
        assert!(earn(EarnType::Withdraw(Delegation::mock())).returns_asset(&sol.id));

        assert!(!stake(StakeType::Unstake(Delegation::mock())).returns_asset(&sol.id), "unstaked funds arrive after unbonding");
        assert!(!earn(EarnType::Deposit(DelegationValidator::mock())).returns_asset(&sol.id));
        assert!(!TransactionInputType::Transfer { asset: sol.clone() }.returns_asset(&sol.id));
    }

    #[test]
    fn test_calculate_spending() {
        let transfer = TransactionInputType::Transfer { asset: Asset::mock_sol() };
        let ok = TransferAmountInput::mock(transfer.clone(), 10_000_000, 100_000_000, 100_000_000).calculate().unwrap();
        assert_eq!(ok.value, BigInt::from(10_000_000));
        assert_eq!(ok.network_fee, BigInt::from(FEE));
        assert!(!ok.is_max_amount);

        assert_eq!(
            TransferAmountInput::mock(transfer.clone(), 20_000_000, 10_000_000, 10_000_000).calculate().unwrap_err(),
            TransferAmountError::InsufficientBalance {
                asset_id: Asset::mock_sol().id,
                required: BigInt::from(20_005_000u64),
                available: BigInt::from(10_000_000u64),
            },
            "sending more than the balance is insufficient balance, not a reserve problem"
        );

        let full_balance_payment = TransferAmountInput::mock(TransactionInputType::Transfer { asset: Asset::mock_btc() }, 100_000_000, 100_000_000, 100_000_000);
        assert_eq!(
            full_balance_payment.calculate().unwrap_err(),
            TransferAmountError::InsufficientBalance {
                asset_id: Asset::mock_btc().id,
                required: BigInt::from(100_005_000u64),
                available: BigInt::from(100_000_000u64),
            },
            "a fixed amount equal to the whole balance is not treated as max, so the fee on top makes it insufficient"
        );

        let mut insufficient_fee = TransferAmountInput::mock(transfer, 10_000_000, 100_000_000, 100_000_000);
        insufficient_fee.fee_asset_balance = BigInt::from(1_000);
        assert_eq!(
            insufficient_fee.calculate().unwrap_err(),
            TransferAmountError::InsufficientNetworkFee {
                asset_id: Asset::mock_sol().id,
                required: BigInt::from(FEE),
                available: BigInt::from(1_000),
            }
        );

        let mut swap_data = SwapData::mock_transfer(SwapProvider::NearIntents, "100", "1000000", "deposit");
        swap_data.quote.min_from_value = Some(num_bigint::BigUint::from(200u64));
        let below_minimum = TransferAmountInput::mock(
            TransactionInputType::Swap {
                from_asset: Asset::mock_sol(),
                to_asset: Asset::mock_eth(),
                swap_data,
            },
            100,
            100_000_000,
            100_000_000,
        );
        assert_eq!(
            below_minimum.calculate().unwrap_err(),
            TransferAmountError::BelowSwapMinimum {
                asset_id: Asset::mock_sol().id,
                provider: SwapProvider::NearIntents,
                minimum: BigInt::from(200),
                value: BigInt::from(100),
            }
        );

        let mut swap_data = SwapData::mock_transfer(SwapProvider::NearIntents, "100000000", "1000000", "deposit");
        swap_data.quote.min_from_value = Some(num_bigint::BigUint::from(100_000_000 - FEE + 1));
        let mut max_below_minimum = TransferAmountInput::mock(
            TransactionInputType::Swap {
                from_asset: Asset::mock_sol(),
                to_asset: Asset::mock_eth(),
                swap_data: swap_data.clone(),
            },
            100_000_000,
            100_000_000,
            100_000_000,
        );
        max_below_minimum.is_max_amount = true;
        assert_eq!(
            max_below_minimum.calculate().unwrap_err(),
            TransferAmountError::BelowSwapMinimum {
                asset_id: Asset::mock_sol().id,
                provider: SwapProvider::NearIntents,
                minimum: BigInt::from(100_000_000 - FEE + 1),
                value: BigInt::from(100_000_000 - FEE),
            }
        );

        swap_data.quote.min_from_value = Some(num_bigint::BigUint::from(100_000_000 - FEE));
        let mut max_at_minimum = TransferAmountInput::mock(
            TransactionInputType::Swap {
                from_asset: Asset::mock_sol(),
                to_asset: Asset::mock_eth(),
                swap_data,
            },
            100_000_000,
            100_000_000,
            100_000_000,
        );
        max_at_minimum.is_max_amount = true;
        assert!(max_at_minimum.calculate().is_ok(), "a max swap exactly at the minimum still goes through");
    }

    #[test]
    fn test_calculate_zero_value_still_spends() {
        let below_minimum = TransferAmountInput::mock(TransactionInputType::Transfer { asset: Asset::mock_sol() }, 0, SOLANA_MINIMUM_ACCOUNT_BALANCE, SOLANA_MINIMUM_ACCOUNT_BALANCE);
        assert_eq!(
            below_minimum.calculate().unwrap_err(),
            TransferAmountError::MinimumAccountBalanceTooLow {
                asset_id: Asset::mock_sol().id,
                required: BigInt::from(SOLANA_MINIMUM_ACCOUNT_BALANCE),
                available: BigInt::from(SOLANA_MINIMUM_ACCOUNT_BALANCE - FEE),
            },
            "a zero value transfer still spends the fee, so the minimum balance rule applies"
        );

        let hypercore = Asset::from_chain(Chain::HyperCore);
        let mut zero_transfer = TransferAmountInput::mock(TransactionInputType::Transfer { asset: hypercore.clone() }, 0, 1_000_000, 0);
        zero_transfer.fee_asset = hypercore.id;
        assert_eq!(
            zero_transfer.calculate().unwrap_err(),
            TransferAmountError::InsufficientNetworkFee {
                asset_id: Asset::from_chain(Chain::HyperCore).id,
                required: BigInt::from(FEE),
                available: BigInt::ZERO,
            },
            "the HyperCore fee exemption is for non-spending types, not for zero amounts"
        );
    }

    #[test]
    fn test_calculate_minimum_account_balance() {
        let transfer = TransactionInputType::Transfer { asset: Asset::mock_sol() };
        assert_eq!(
            TransferAmountInput::mock(transfer.clone(), 999_000, 1_000_000, 1_000_000).calculate().unwrap_err(),
            TransferAmountError::MinimumAccountBalanceTooLow {
                asset_id: Asset::mock_sol().id,
                required: BigInt::from(SOLANA_MINIMUM_ACCOUNT_BALANCE),
                available: BigInt::from(-4_000),
            },
            "sending almost the whole balance is a reserve problem, not insufficient balance"
        );

        assert_eq!(
            TransferAmountInput::mock(TransactionInputType::Transfer { asset: Asset::mock() }, 999_000, 1_000_000, 1_000_000).calculate().unwrap_err(),
            TransferAmountError::InsufficientBalance {
                asset_id: Asset::mock().id,
                required: BigInt::from(1_004_000u64),
                available: BigInt::from(1_000_000u64),
            },
            "a chain without a rent-exempt minimum reports insufficient balance, not a reserve problem"
        );

        let exactly_minimum = 10_000_000 + FEE + SOLANA_MINIMUM_ACCOUNT_BALANCE;
        assert!(
            TransferAmountInput::mock(transfer.clone(), 10_000_000, exactly_minimum, exactly_minimum).calculate().is_ok(),
            "leaving exactly the rent-exempt minimum keeps the account, so it is allowed"
        );

        assert_eq!(
            TransferAmountInput::mock(transfer.clone(), 10_000_000, exactly_minimum - 1, exactly_minimum - 1).calculate().unwrap_err(),
            TransferAmountError::MinimumAccountBalanceTooLow {
                asset_id: Asset::mock_sol().id,
                required: BigInt::from(SOLANA_MINIMUM_ACCOUNT_BALANCE),
                available: BigInt::from(SOLANA_MINIMUM_ACCOUNT_BALANCE - 1),
            }
        );

        let mut max = TransferAmountInput::mock(transfer, 1_000_000_000, 1_000_000_000, 1_000_000_000);
        max.is_max_amount = true;
        let result = max.calculate().unwrap();
        assert_eq!(result.value, BigInt::from(1_000_000_000 - FEE));
        assert!(result.is_max_amount);

        const RESERVED_FOR_FEES: u64 = 5_000_000;
        let mut max_with_reserve = TransferAmountInput::mock(
            TransactionInputType::Stake {
                asset: Asset::mock_sol(),
                stake_type: StakeType::Stake(DelegationValidator::mock()),
            },
            1_000_000_000 - RESERVED_FOR_FEES,
            1_000_000_000,
            1_000_000_000,
        );
        max_with_reserve.is_max_amount = true;
        assert_eq!(
            max_with_reserve.calculate().unwrap().value,
            BigInt::from(1_000_000_000 - RESERVED_FOR_FEES),
            "the amount screen already reserved for fees, core must not spend that reserve"
        );

        let dot = TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Polkadot) };
        assert!(
            TransferAmountInput::mock(dot.clone(), 10_000_000_000, 15_000_000_000, 15_000_000_000).calculate().is_ok(),
            "leaving 0.5 DOT keeps the account on Asset Hub"
        );
        assert_eq!(
            TransferAmountInput::mock(dot, 10_000_000_000, 10_100_004_999, 10_100_004_999).calculate().unwrap_err(),
            TransferAmountError::MinimumAccountBalanceTooLow {
                asset_id: AssetId::from_chain(Chain::Polkadot),
                required: BigInt::from(100_000_000),
                available: BigInt::from(99_999_999),
            }
        );
    }

    #[test]
    fn test_calculate_fee_payer_keeps_minimum_balance() {
        let rent_and_fee = 754_475 + FEE;
        let calculate = |input_type, sol_balance| {
            let mut input = TransferAmountInput::mock(input_type, 0, 10_000_000, sol_balance);
            input.fee = BigInt::from(rent_and_fee);
            input.calculate()
        };
        let token = TransactionInputType::Transfer { asset: Asset::mock_spl_token() };
        let nft = TransactionInputType::TransferNft {
            asset: Asset::mock_sol(),
            nft_asset: NFTAsset::mock(),
        };
        let swap_into_sol = TransactionInputType::Swap {
            from_asset: Asset::mock_spl_token(),
            to_asset: Asset::mock_sol(),
            swap_data: SwapData::mock(),
        };

        assert_eq!(
            calculate(token.clone(), 1_000_000).unwrap_err(),
            TransferAmountError::MinimumAccountBalanceTooLow {
                asset_id: Asset::mock_sol().id,
                required: BigInt::from(SOLANA_MINIMUM_ACCOUNT_BALANCE),
                available: BigInt::from(240_525),
            }
        );
        assert!(calculate(token, rent_and_fee + SOLANA_MINIMUM_ACCOUNT_BALANCE).is_ok());
        assert!(calculate(nft, 1_000_000).is_err());
        assert!(calculate(swap_into_sol, 1_000_000).is_ok(), "a swap into SOL pays the fee payer back in the same transaction");
    }

    #[test]
    fn test_calculate_keeps_reserve() {
        const RESERVE: u64 = 754_475;
        let sol = Asset::mock_sol();
        let token = Asset::mock_spl_token();
        let calculate = |from_asset: &Asset, to_asset: &Asset, value, sol_balance| {
            let input_type = TransactionInputType::Swap {
                from_asset: from_asset.clone(),
                to_asset: to_asset.clone(),
                swap_data: SwapData::mock(),
            };
            let available_value = if from_asset.id == sol.id { sol_balance } else { value };
            TransferAmountInput {
                reserve: BigInt::from(RESERVE),
                ..TransferAmountInput::mock(input_type, value, available_value, sol_balance)
            }
            .calculate()
        };
        let minimum_too_low = |available: u64| TransferAmountError::MinimumAccountBalanceTooLow {
            asset_id: sol.id.clone(),
            required: BigInt::from(RESERVE),
            available: BigInt::from(available),
        };

        assert_eq!(calculate(&token, &sol, 100_000, 700_000).unwrap_err(), minimum_too_low(695_000));
        assert!(calculate(&token, &sol, 100_000, RESERVE + FEE).is_ok());
        assert_eq!(calculate(&sol, &token, 1_300_000, 2_000_000).unwrap_err(), minimum_too_low(695_000));
        assert!(calculate(&sol, &token, 2_000_000 - RESERVE - FEE, 2_000_000).is_ok(), "the reserve comes back, so it stands in for the minimum balance");

        let max = |swap_data: SwapData, value: u64| {
            TransferAmountInput {
                reserve: BigInt::from(RESERVE),
                is_max_amount: true,
                ..TransferAmountInput::mock(
                    TransactionInputType::Swap {
                        from_asset: sol.clone(),
                        to_asset: token.clone(),
                        swap_data,
                    },
                    value,
                    2_000_000,
                    2_000_000,
                )
            }
            .calculate()
        };
        assert_eq!(max(SwapData::mock(), 2_000_000 - FEE).unwrap_err(), minimum_too_low(0), "Max still keeps the reserve");
        assert_eq!(
            max(SwapData::mock_transfer(SwapProvider::NearIntents, "1", "1", "deposit"), 2_000_000).unwrap().value,
            BigInt::from(2_000_000 - FEE - RESERVE),
            "Max leaves the reserve out of what it spends"
        );
    }

    #[test]
    fn test_calculate_max_never_trims_a_contract_swap_below_the_quoted_amount() {
        const TON_FEE_WITH_ATTACHMENT: u64 = 320_000_000;
        let fits = TransferAmountInput {
            fee: BigInt::from(TON_FEE_WITH_ATTACHMENT),
            is_max_amount: true,
            ..TransferAmountInput::mock(
                TransactionInputType::Swap {
                    from_asset: Asset::from_chain(Chain::Ton),
                    to_asset: Asset::mock_ton_usdt(),
                    swap_data: SwapData::mock_contract(SwapProvider::StonfiV2, "885893271", "1000000", "1195893271"),
                },
                885_893_271,
                1_215_893_271,
                1_215_893_271,
            )
        }
        .calculate()
        .unwrap();
        assert_eq!(fits.value, BigInt::from(885_893_271u64));
        assert!(fits.is_max_amount);

        assert_eq!(
            TransferAmountInput {
                fee: BigInt::from(TON_FEE_WITH_ATTACHMENT),
                is_max_amount: true,
                ..TransferAmountInput::mock(
                    TransactionInputType::Swap {
                        from_asset: Asset::from_chain(Chain::Ton),
                        to_asset: Asset::mock_ton_usdt(),
                        swap_data: SwapData::mock_contract(SwapProvider::StonfiV2, "1195893271", "1000000", "1505893271"),
                    },
                    1_195_893_271,
                    1_215_893_271,
                    1_215_893_271,
                )
            }
            .calculate()
            .unwrap_err(),
            TransferAmountError::InsufficientBalance {
                asset_id: AssetId::from_chain(Chain::Ton),
                required: BigInt::from(1_515_893_271u64),
                available: BigInt::from(1_215_893_271u64),
            },
            "a contract swap sends the quoted amount, so confirm must refuse it rather than show a trimmed one"
        );

        let transfer_swap = TransactionInputType::Swap {
            from_asset: Asset::from_chain(Chain::Ton),
            to_asset: Asset::mock_sol(),
            swap_data: SwapData::mock_transfer(SwapProvider::NearIntents, "1215893271", "1000000", "deposit"),
        };
        let trimmed = TransferAmountInput {
            fee: BigInt::from(TON_FEE_WITH_ATTACHMENT),
            is_max_amount: true,
            ..TransferAmountInput::mock(transfer_swap, 1_215_893_271, 1_215_893_271, 1_215_893_271)
        }
        .calculate()
        .unwrap();
        assert_eq!(trimmed.value, BigInt::from(1_215_893_271u64 - TON_FEE_WITH_ATTACHMENT));
    }

    #[test]
    fn test_calculate_non_spending() {
        let unstake = TransferAmountInput::mock(
            TransactionInputType::Stake {
                asset: Asset::mock_sol(),
                stake_type: StakeType::Unstake(Delegation::mock()),
            },
            649_953_059,
            649_953_059,
            5_000_000,
        );
        let result = unstake.calculate().unwrap();
        assert_eq!(result.value, BigInt::from(649_953_059u64));

        let mut unstake_without_fee = unstake;
        unstake_without_fee.fee_asset_balance = BigInt::from(1_000);
        assert_eq!(
            unstake_without_fee.calculate().unwrap_err(),
            TransferAmountError::InsufficientNetworkFee {
                asset_id: Asset::mock_sol().id,
                required: BigInt::from(FEE),
                available: BigInt::from(1_000),
            }
        );

        let below_reserve_unstake = TransferAmountInput::mock(
            TransactionInputType::Stake {
                asset: Asset::mock_sol(),
                stake_type: StakeType::Unstake(Delegation::mock()),
            },
            100,
            100,
            5_000_000,
        );
        assert!(below_reserve_unstake.calculate().is_ok(), "unstaking never spends the balance, so a delegation below the reserve is still allowed");

        let approve = TransferAmountInput::mock(
            TransactionInputType::TokenApprove {
                asset: Asset::mock_spl_token(),
                approval_data: ApprovalData::mock(),
            },
            0,
            0,
            5_000_000,
        );
        assert!(approve.calculate().is_ok());

        let activate = TransferAmountInput::mock(
            TransactionInputType::Account {
                asset: Asset::mock_spl_token(),
                account_type: AccountDataType::Activate,
            },
            0,
            0,
            5_000_000,
        );
        assert!(activate.calculate().is_ok());
    }

    #[test]
    fn test_calculate_a_tron_vote_pays_its_fee_from_liquid_trx() {
        let asset = Asset::from_chain(Chain::Tron);
        let vote = TransactionInputType::Stake {
            asset: asset.clone(),
            stake_type: StakeType::Stake(DelegationValidator::mock()),
        };
        let frozen = 100_000_000;

        for is_max_amount in [true, false] {
            let input = TransferAmountInput {
                is_max_amount,
                ..TransferAmountInput::mock(vote.clone(), frozen, frozen, 50_000_000)
            };
            assert_eq!(input.calculate().unwrap().value, BigInt::from(frozen), "max: {is_max_amount}");
        }
        assert_eq!(
            TransferAmountInput::mock(vote, frozen, frozen, 1_000).calculate().unwrap_err(),
            TransferAmountError::InsufficientNetworkFee {
                asset_id: asset.id,
                required: BigInt::from(FEE),
                available: BigInt::from(1_000),
            }
        );
    }

    #[test]
    fn test_calculate_destination_account_activation() {
        let asset = Asset::from_chain(Chain::Xrp);
        let xrp = TransactionInputType::Transfer { asset: asset.clone() };
        let mut missing = TransferAmountInput::mock(xrp.clone(), 500_000, 5_000_000, 5_000_000);
        missing.destination_account_exists = Some(false);
        assert_eq!(
            missing.calculate().unwrap_err(),
            TransferAmountError::DestinationAccountActivation {
                asset_id: asset.id,
                required: BigInt::from(1_000_000),
                value: BigInt::from(500_000),
            }
        );

        let mut enough = TransferAmountInput::mock(xrp.clone(), 1_000_000, 5_000_000, 5_000_000);
        enough.destination_account_exists = Some(false);
        assert!(enough.calculate().is_ok());

        let mut exists = TransferAmountInput::mock(xrp, 500_000, 5_000_000, 5_000_000);
        exists.destination_account_exists = Some(true);
        assert!(exists.calculate().is_ok());

        let mut stellar = TransferAmountInput::mock(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Stellar) }, 5_000_000, 20_000_000, 20_000_000);
        stellar.destination_account_exists = Some(false);
        assert_eq!(
            stellar.calculate().unwrap_err(),
            TransferAmountError::DestinationAccountActivation {
                asset_id: Asset::from_chain(Chain::Stellar).id,
                required: BigInt::from(10_000_000),
                value: BigInt::from(5_000_000),
            }
        );

        let solana = TransactionInputType::Transfer { asset: Asset::mock_sol() };
        let mut empty = TransferAmountInput::mock(solana.clone(), SOLANA_MINIMUM_ACCOUNT_BALANCE - 1, 5_000_000, 5_000_000);
        empty.destination_account_exists = Some(false);
        assert_eq!(
            empty.calculate().unwrap_err(),
            TransferAmountError::DestinationAccountActivation {
                asset_id: Asset::mock_sol().id,
                required: BigInt::from(SOLANA_MINIMUM_ACCOUNT_BALANCE),
                value: BigInt::from(SOLANA_MINIMUM_ACCOUNT_BALANCE - 1),
            }
        );

        let mut at_rent = TransferAmountInput::mock(solana.clone(), SOLANA_MINIMUM_ACCOUNT_BALANCE, 5_000_000, 5_000_000);
        at_rent.destination_account_exists = Some(false);
        assert!(at_rent.calculate().is_ok());

        let mut funded = TransferAmountInput::mock(solana, 1, 5_000_000, 5_000_000);
        funded.destination_account_exists = Some(true);
        assert!(funded.calculate().is_ok());

        let mut ethereum = TransferAmountInput::mock(TransactionInputType::Transfer { asset: Asset::mock() }, 1, 100_000, 100_000);
        ethereum.destination_account_exists = Some(false);
        assert!(ethereum.calculate().is_ok());
    }

    #[test]
    fn test_calculate_a_swap_deposit_follows_the_rules_of_a_send() {
        let calculate = |input_type: TransactionInputType, fee_asset: &Asset, value: u64, fee_asset_balance: u64| {
            TransferAmountInput {
                fee_asset: fee_asset.id.clone(),
                destination_account_exists: Some(false),
                ..TransferAmountInput::mock(input_type, value, 5_000_000, fee_asset_balance)
            }
            .calculate()
        };
        let (sol, xrp, token) = (Asset::mock_sol(), Asset::from_chain(Chain::Xrp), Asset::mock_spl_token());

        for (asset, to_asset, fee_asset, value, fee_asset_balance, is_allowed, rule) in [
            (&xrp, &sol, &xrp, 500_000, 5_000_000, false, "a new account needs its minimum"),
            (&xrp, &sol, &xrp, 1_000_000, 5_000_000, true, "the minimum opens the account"),
            (&*HYPERCORE_HYPE, &sol, &*HYPERCORE_SPOT_USDC, 1_000_000, 0, false, "the fee is not taken out of what the swap pays"),
            (&token, &sol, &sol, 1_000_000, SOLANA_MINIMUM_ACCOUNT_BALANCE, false, "the coin arrives later, so the fee payer keeps its minimum"),
        ] {
            let deposit = TransactionInputType::Swap {
                from_asset: asset.clone(),
                to_asset: to_asset.clone(),
                swap_data: SwapData::mock_transfer(SwapProvider::NearIntents, &value.to_string(), "1", "deposit"),
            };
            let send = calculate(TransactionInputType::Transfer { asset: asset.clone() }, fee_asset, value, fee_asset_balance);

            assert_eq!(send.is_ok(), is_allowed, "{rule}");
            assert_eq!(calculate(deposit, fee_asset, value, fee_asset_balance), send, "{rule}");
        }
    }

    #[test]
    fn test_calculate_a_hypercore_swap_pays_its_fee_out_of_the_received_token() {
        let sell = TransactionInputType::Swap {
            from_asset: HYPERCORE_HYPE.clone(),
            to_asset: HYPERCORE_SPOT_USDC.clone(),
            swap_data: SwapData::mock_with_values(SwapProvider::Hyperliquid, "12000000", "1038732400"),
        };
        let amount = TransferAmountInput {
            fee_asset: HYPERCORE_SPOT_USDC.id.clone(),
            is_max_amount: true,
            ..TransferAmountInput::mock(sell, 12_000_000, 12_000_000, 0)
        }
        .calculate()
        .unwrap();

        assert_eq!(amount.value, BigInt::from(12_000_000), "selling all HYPE with no USDC on hand still sends the whole amount");
    }

    #[test]
    fn test_calculate_perpetual_never_spends_wallet_balance() {
        let asset = Asset::from_chain(Chain::HyperCore);

        let open = TransferAmountInput::mock(
            TransactionInputType::Perpetual {
                asset: asset.clone(),
                perpetual_type: PerpetualType::Open {
                    data: PerpetualConfirmData::mock(PerpetualDirection::Long, 0, None, None),
                },
            },
            1_010_000_000,
            0,
            0,
        );
        assert!(open.calculate().is_ok(), "a perpetual is margined from the perpetual account, so an empty wallet must not gate opening it");

        let close = TransferAmountInput::mock(
            TransactionInputType::Perpetual {
                asset,
                perpetual_type: PerpetualType::Close {
                    data: PerpetualConfirmData::mock(PerpetualDirection::Long, 0, None, None),
                },
            },
            100,
            0,
            0,
        );
        assert!(close.calculate().is_ok());
    }
}
