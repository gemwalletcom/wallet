use crate::OptionStringExt;
use crate::contract_call_data::ContractCallData;
use crate::earn_type::EarnType;
use crate::stake_type::StakeType;
use crate::swap::{ApprovalData, SwapData, SwapQuoteData, SwapQuoteDataType};
use crate::transaction_fee::TransactionFee;
use crate::transaction_load_metadata::TransactionLoadMetadata;
use crate::{ApplicationMetadata, Asset, AssetId, GasPriceType, PaymentInvoice, PerpetualType, SignerError, TransactionType, TransferDataExtra, nft::NFTAsset, perpetual::AccountDataType};
use num_bigint::BigInt;
use num_bigint::BigUint;
use num_traits::ToPrimitive;
use std::collections::HashMap;
use std::ops::Deref;

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum TransactionInputType {
    Transfer { asset: Asset },
    Deposit { asset: Asset },
    Withdrawal { asset: Asset },
    Swap { from_asset: Asset, to_asset: Asset, swap_data: SwapData },
    Stake { asset: Asset, stake_type: StakeType },
    TokenApprove { asset: Asset, approval_data: ApprovalData },
    Generic { asset: Asset, metadata: ApplicationMetadata, extra: TransferDataExtra },
    Payment { asset: Asset, invoice: PaymentInvoice, extra: TransferDataExtra },
    TransferNft { asset: Asset, nft_asset: NFTAsset },
    Account { asset: Asset, account_type: AccountDataType },
    Perpetual { asset: Asset, perpetual_type: PerpetualType },
    Earn { asset: Asset, earn_type: EarnType, data: ContractCallData },
}

impl TransactionInputType {
    pub fn get_asset(&self) -> &Asset {
        match self {
            TransactionInputType::Transfer { asset } | TransactionInputType::Withdrawal { asset } => asset,
            TransactionInputType::Deposit { asset } => asset,
            TransactionInputType::Swap { from_asset: asset, .. } => asset,
            TransactionInputType::Stake { asset, .. } => asset,
            TransactionInputType::TokenApprove { asset, .. } => asset,
            TransactionInputType::Generic { asset, .. } | TransactionInputType::Payment { asset, .. } => asset,
            TransactionInputType::TransferNft { asset, .. } => asset,
            TransactionInputType::Account { asset, .. } => asset,
            TransactionInputType::Perpetual { asset, .. } => asset,
            TransactionInputType::Earn { asset, .. } => asset,
        }
    }

    pub fn get_payment_invoice(&self) -> Option<&PaymentInvoice> {
        match self {
            TransactionInputType::Payment { invoice, .. } => Some(invoice),
            TransactionInputType::Transfer { .. }
            | TransactionInputType::Deposit { .. }
            | TransactionInputType::Withdrawal { .. }
            | TransactionInputType::Swap { .. }
            | TransactionInputType::Stake { .. }
            | TransactionInputType::TokenApprove { .. }
            | TransactionInputType::Generic { .. }
            | TransactionInputType::TransferNft { .. }
            | TransactionInputType::Account { .. }
            | TransactionInputType::Perpetual { .. }
            | TransactionInputType::Earn { .. } => None,
        }
    }

    pub fn get_swap_data(&self) -> Result<&SwapData, &'static str> {
        match self {
            TransactionInputType::Swap { swap_data, .. } => Ok(swap_data),
            _ => Err("expected swap transaction"),
        }
    }

    pub fn get_generic_data(&self) -> Result<&TransferDataExtra, &'static str> {
        match self {
            TransactionInputType::Generic { extra, .. } | TransactionInputType::Payment { extra, .. } => Ok(extra),
            _ => Err("expected generic transaction"),
        }
    }

    pub fn get_approval_data(&self) -> Result<&ApprovalData, &'static str> {
        match self {
            TransactionInputType::TokenApprove { approval_data: approval, .. } => Ok(approval),
            _ => Err("expected token approval transaction"),
        }
    }

    pub fn get_nft_asset(&self) -> Result<&NFTAsset, &'static str> {
        match self {
            TransactionInputType::TransferNft { nft_asset: nft, .. } => Ok(nft),
            _ => Err("expected NFT transfer transaction"),
        }
    }

    pub fn get_earn_data(&self) -> Result<&ContractCallData, &'static str> {
        match self {
            TransactionInputType::Earn { data, .. } => Ok(data),
            _ => Err("expected earn transaction"),
        }
    }

    pub fn get_stake_type(&self) -> Result<&StakeType, &'static str> {
        match self {
            TransactionInputType::Stake { stake_type, .. } => Ok(stake_type),
            _ => Err("expected stake transaction"),
        }
    }

    pub fn get_perpetual_type(&self) -> Result<&PerpetualType, &'static str> {
        match self {
            TransactionInputType::Perpetual { perpetual_type, .. } => Ok(perpetual_type),
            _ => Err("expected perpetual transaction"),
        }
    }

    pub fn swap_to_address(&self) -> Option<&str> {
        match self {
            TransactionInputType::Swap { swap_data, .. } => Some(&swap_data.data.to),
            _ => None,
        }
    }

    pub(crate) fn swap_deposit(&self) -> Option<(&Asset, &SwapQuoteData)> {
        match self {
            TransactionInputType::Swap { from_asset, swap_data, .. } => match swap_data.data.data_type {
                SwapQuoteDataType::Transfer => Some((from_asset, &swap_data.data)),
                SwapQuoteDataType::Contract => None,
            },
            _ => None,
        }
    }

    pub fn swap_deposit_as_transfer(self) -> Self {
        match self.swap_deposit() {
            Some((asset, _)) => TransactionInputType::Transfer { asset: asset.clone() },
            None => self,
        }
    }

    pub fn get_recipient_asset(&self) -> &Asset {
        match self {
            TransactionInputType::Transfer { asset } | TransactionInputType::Withdrawal { asset } => asset,
            TransactionInputType::Deposit { asset } => asset,
            TransactionInputType::Swap { to_asset: asset, .. } => asset,
            TransactionInputType::Stake { asset, .. } => asset,
            TransactionInputType::TokenApprove { asset, .. } => asset,
            TransactionInputType::Generic { asset, .. } | TransactionInputType::Payment { asset, .. } => asset,
            TransactionInputType::TransferNft { asset, .. } => asset,
            TransactionInputType::Account { asset, .. } => asset,
            TransactionInputType::Perpetual { asset, .. } => asset,
            TransactionInputType::Earn { asset, .. } => asset,
        }
    }

    pub fn transaction_type(&self) -> TransactionType {
        match self {
            TransactionInputType::Transfer { .. } | TransactionInputType::Withdrawal { .. } | TransactionInputType::Deposit { .. } => TransactionType::Transfer,
            TransactionInputType::Swap { .. } => TransactionType::Swap,
            TransactionInputType::Stake { stake_type, .. } => match stake_type {
                StakeType::Stake(_) => TransactionType::StakeDelegate,
                StakeType::Unstake(_) => TransactionType::StakeUndelegate,
                StakeType::Redelegate(_) => TransactionType::StakeRedelegate,
                StakeType::Rewards(_) => TransactionType::StakeRewards,
                StakeType::Withdraw(_) => TransactionType::StakeWithdraw,
                StakeType::Freeze(_) => TransactionType::StakeFreeze,
                StakeType::Unfreeze(_) => TransactionType::StakeUnfreeze,
            },
            TransactionInputType::TokenApprove { .. } => TransactionType::TokenApproval,
            TransactionInputType::Generic { extra, .. } | TransactionInputType::Payment { extra, .. } => extra.transaction_type.clone(),
            TransactionInputType::TransferNft { .. } => TransactionType::TransferNFT,
            TransactionInputType::Account { .. } => TransactionType::AssetActivation,
            TransactionInputType::Perpetual { perpetual_type, .. } => match perpetual_type {
                PerpetualType::Open { .. } | PerpetualType::Increase { .. } => TransactionType::PerpetualOpenPosition,
                PerpetualType::Close { .. } | PerpetualType::Reduce { .. } => TransactionType::PerpetualClosePosition,
                PerpetualType::Modify { .. } => TransactionType::PerpetualModifyPosition,
            },
            TransactionInputType::Earn { earn_type, .. } => match earn_type {
                EarnType::Deposit(_) => TransactionType::EarnDeposit,
                EarnType::Withdraw(_) => TransactionType::EarnWithdraw,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct TransactionLoadInput {
    pub input_type: TransactionInputType,
    pub sender_address: String,
    pub sender_public_key: Option<String>,
    pub destination_address: String,
    pub value: BigUint,
    pub gas_price: GasPriceType,
    pub memo: Option<String>,
    pub is_max_value: bool,
    pub metadata: TransactionLoadMetadata,
}

impl TransactionLoadInput {
    pub fn default_fee(&self) -> TransactionFee {
        TransactionFee {
            fee: self.gas_price.total_fee(),
            gas_price_type: self.gas_price.clone(),
            gas_limit: 0.into(),
            options: HashMap::new(),
            fee_asset: AssetId::from_chain(self.input_type.get_asset().chain()),
        }
    }
}

impl TransactionLoadInput {
    pub fn swap_deposit_as_transfer(self) -> Self {
        let Some((asset, deposit)) = self.input_type.swap_deposit() else {
            return self;
        };
        Self {
            input_type: TransactionInputType::Transfer { asset: asset.clone() },
            destination_address: deposit.to.clone(),
            value: deposit.value.clone().min(self.value),
            memo: deposit.memo.clone(),
            ..self
        }
    }

    pub fn get_data_extra(&self) -> Result<&TransferDataExtra, &'static str> {
        self.input_type.get_generic_data()
    }

    pub fn get_memo(&self) -> Option<&str> {
        self.memo.as_deref().non_empty()
    }

    pub fn value_as_u64(&self) -> Result<u64, SignerError> {
        self.value.to_u64().ok_or_else(|| SignerError::invalid_input("transaction amount is too large"))
    }

    pub fn value_as_bigint(&self) -> BigInt {
        BigInt::from(self.value.clone())
    }
}

#[derive(Debug, Clone)]
pub struct SignerInput {
    pub input: TransactionLoadInput,
    pub fee: TransactionFee,
}

impl SignerInput {
    pub fn new(input: TransactionLoadInput, fee: TransactionFee) -> Self {
        Self { input, fee }
    }

    pub fn swap_deposit_as_transfer(self) -> Self {
        Self {
            input: self.input.swap_deposit_as_transfer(),
            ..self
        }
    }
}

impl Deref for SignerInput {
    type Target = TransactionLoadInput;

    fn deref(&self) -> &Self::Target {
        &self.input
    }
}

#[derive(Debug, Clone)]
pub struct TransactionLoadData {
    pub fee: TransactionFee,
    pub metadata: TransactionLoadMetadata,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Asset, DelegationValidator, PerpetualConfirmData, PerpetualDirection, Resource, SwapProvider, TransactionPreloadInput};

    #[test]
    fn transaction_types() {
        assert_eq!(TransactionInputType::Transfer { asset: Asset::mock() }.transaction_type(), TransactionType::Transfer);
        assert_eq!(
            TransactionInputType::Stake {
                asset: Asset::mock(),
                stake_type: StakeType::Stake(DelegationValidator::mock())
            }
            .transaction_type(),
            TransactionType::StakeDelegate
        );
        assert_eq!(
            TransactionInputType::Stake {
                asset: Asset::mock(),
                stake_type: StakeType::Freeze(Resource::Bandwidth)
            }
            .transaction_type(),
            TransactionType::StakeFreeze
        );
        assert_eq!(
            TransactionInputType::Stake {
                asset: Asset::mock(),
                stake_type: StakeType::Unfreeze(Resource::Bandwidth)
            }
            .transaction_type(),
            TransactionType::StakeUnfreeze
        );
        assert_eq!(
            TransactionInputType::Perpetual {
                asset: Asset::mock(),
                perpetual_type: PerpetualType::Open {
                    data: PerpetualConfirmData::mock(PerpetualDirection::Long, 0, None, None)
                }
            }
            .transaction_type(),
            TransactionType::PerpetualOpenPosition
        );
    }

    #[test]
    fn transaction_input_accessors() {
        let stake_type = StakeType::Freeze(Resource::Bandwidth);
        let stake_input = TransactionInputType::Stake { asset: Asset::mock(), stake_type };
        match stake_input.get_stake_type().unwrap() {
            StakeType::Freeze(resource) => assert_eq!(resource, &Resource::Bandwidth),
            StakeType::Stake(_) | StakeType::Unstake(_) | StakeType::Redelegate(_) | StakeType::Rewards(_) | StakeType::Withdraw(_) | StakeType::Unfreeze(_) => {
                panic!("expected freeze stake type")
            }
        }

        let perpetual_type = PerpetualType::Open {
            data: PerpetualConfirmData::mock(PerpetualDirection::Long, 11, None, None),
        };
        let perpetual_input = TransactionInputType::Perpetual { asset: Asset::mock(), perpetual_type };
        match perpetual_input.get_perpetual_type().unwrap() {
            PerpetualType::Open { data } => assert_eq!(data.asset_index, 11),
            PerpetualType::Close { .. } | PerpetualType::Modify { .. } | PerpetualType::Increase { .. } | PerpetualType::Reduce { .. } => panic!("expected open perpetual type"),
        }

        assert_eq!(TransactionInputType::Transfer { asset: Asset::mock() }.get_stake_type().unwrap_err(), "expected stake transaction");
        assert_eq!(TransactionInputType::Transfer { asset: Asset::mock() }.get_perpetual_type().unwrap_err(), "expected perpetual transaction");
    }

    #[test]
    fn test_a_swap_deposit_is_sent_as_a_plain_transfer() {
        let load = |swap_data: SwapData, value: u32| TransactionLoadInput {
            destination_address: "wallet".to_string(),
            value: value.into(),
            is_max_value: true,
            ..TransactionLoadInput::mock_with_input_type(TransactionInputType::Swap {
                from_asset: Asset::mock_sol(),
                to_asset: Asset::mock_btc(),
                swap_data,
            })
        };
        let deposit = SwapData {
            data: SwapQuoteData::new_transfer("deposit".to_string(), 500u32.into(), Some("memo".to_string())),
            ..SwapData::mock()
        };

        for (value, sent) in [(500, 500), (490, 490), (999, 500)] {
            let transfer = load(deposit.clone(), value).swap_deposit_as_transfer();
            assert_eq!((transfer.input_type.transaction_type(), transfer.input_type.get_asset()), (TransactionType::Transfer, &Asset::mock_sol()));
            assert_eq!((transfer.destination_address.as_str(), transfer.memo.as_deref(), transfer.is_max_value), ("deposit", Some("memo"), true));
            assert_eq!(transfer.value, BigUint::from(sent as u32), "{value}: never more than the provider quoted or the wallet can send");
        }

        let preload = |swap_data: SwapData| {
            TransactionPreloadInput {
                input_type: load(swap_data, 500).input_type,
                sender_address: "sender".to_string(),
                destination_address: "wallet".to_string(),
                references: vec![],
            }
            .swap_deposit_as_transfer()
        };
        assert_eq!(preload(deposit).destination_address, "deposit");

        let contract = SwapData::mock_with_provider(SwapProvider::Jupiter);
        assert!(load(contract.clone(), 500).swap_deposit_as_transfer().input_type.get_swap_data().is_ok(), "a contract call stays a swap");
        assert_eq!(preload(contract).destination_address, "wallet");
    }

    #[test]
    fn transaction_load_input_value_as_u64() {
        let mut input = TransactionLoadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::mock() },
            sender_address: "sender".to_string(),
            sender_public_key: None,
            destination_address: "destination".to_string(),
            value: BigUint::from(123u32),
            gas_price: GasPriceType::regular(1u64),
            memo: None,
            is_max_value: false,
            metadata: TransactionLoadMetadata::None,
        };

        assert_eq!(input.value_as_u64().unwrap(), 123);

        input.value = BigUint::from(u64::MAX) + BigUint::from(1u32);
        assert_eq!(input.value_as_u64().unwrap_err().to_string(), "Invalid input: transaction amount is too large");
    }
}
