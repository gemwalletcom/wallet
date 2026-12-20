use model_derive::Model;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter, EnumString, IntoEnumIterator};

#[derive(Debug, Clone, Serialize, Deserialize, EnumString, AsRefStr, PartialEq, Eq, PartialOrd, Ord, Hash, EnumIter, Model)]
#[model(swift = "Equatable, CaseIterable, Sendable")]
#[serde(rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
#[derive(Default)]
pub enum TransactionType {
    #[default]
    Transfer,
    #[serde(rename = "transferNFT")]
    #[strum(serialize = "transferNFT")]
    TransferNFT,
    Swap,
    TokenApproval,
    StakeDelegate,
    StakeUndelegate,
    StakeRewards,
    StakeRedelegate,
    StakeWithdraw,
    StakeFreeze,
    StakeUnfreeze,
    AssetActivation,
    SmartContractCall,
    PerpetualOpenPosition,
    PerpetualClosePosition,
    PerpetualModifyPosition,
    EarnDeposit,
    EarnWithdraw,
}

impl TransactionType {
    pub fn all() -> Vec<Self> {
        Self::iter().collect::<Vec<_>>()
    }

    pub fn staking_types() -> Vec<Self> {
        vec![Self::StakeDelegate, Self::StakeUndelegate, Self::StakeRedelegate, Self::StakeRewards]
    }

    pub fn perpetual_types() -> Vec<Self> {
        vec![Self::PerpetualOpenPosition, Self::PerpetualClosePosition, Self::PerpetualModifyPosition]
    }
}
