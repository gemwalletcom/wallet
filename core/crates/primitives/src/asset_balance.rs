use std::collections::HashMap;
use std::error::Error;

use crate::{AssetId, DateTime};
use model_derive::Model;
use num_bigint::{BigInt, BigUint};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressBalances {
    pub coin: AssetBalance,
    pub staking: Option<AssetBalance>,
    pub assets: Vec<AssetBalance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets_error: Option<String>,
}

impl AddressBalances {
    pub fn new(coin: AssetBalance, staking: Option<AssetBalance>, assets: Result<Vec<AssetBalance>, Box<dyn Error + Send + Sync>>) -> Self {
        match assets {
            Ok(assets) => Self { coin, staking, assets, assets_error: None },
            Err(error) => Self {
                coin,
                staking,
                assets: vec![],
                assets_error: Some(error.to_string()),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Model)]
#[model(swift = "Equatable, Hashable, Sendable")]
#[serde(rename_all = "camelCase")]
pub struct AssetBalance {
    pub asset_id: AssetId,
    pub balance: Balance,
    pub is_active: bool,
}

impl AssetBalance {
    pub fn new(asset_id: AssetId, balance: BigUint) -> Self {
        Self {
            asset_id,
            balance: Balance::coin_balance(balance),
            is_active: true,
        }
    }

    pub fn new_zero_balance(asset_id: AssetId) -> Self {
        Self::new(asset_id, BigUint::from(0u32))
    }

    pub fn new_balance(asset_id: AssetId, balance: Balance) -> Self {
        Self { asset_id, balance, is_active: true }
    }

    pub fn new_with_active(asset_id: AssetId, balance: Balance, is_active: bool) -> Self {
        Self { asset_id, balance, is_active }
    }

    pub fn new_staking(asset_id: AssetId, staked: BigUint, pending: BigUint, rewards: BigUint) -> Self {
        Self {
            asset_id,
            balance: Balance::stake_balance(staked, pending, Some(rewards)),
            is_active: true,
        }
    }
    pub fn new_earn(asset_id: AssetId, earn: BigUint) -> Self {
        Self {
            asset_id,
            balance: Balance {
                earn,
                ..Balance::coin_balance(BigUint::from(0u32))
            },
            is_active: true,
        }
    }

    pub fn new_staking_with_metadata(asset_id: AssetId, staked: BigUint, pending: BigUint, rewards: BigUint, metadata: BalanceMetadata) -> Self {
        Self {
            asset_id,
            balance: Balance::stake_balance_with_metadata(staked, pending, Some(rewards), Some(metadata)),
            is_active: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Model)]
#[model(swift = "Equatable, Hashable, Sendable")]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub available: BigUint,
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub frozen: BigUint,
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub locked: BigUint,
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub staked: BigUint,
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub pending: BigUint,
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub pending_unconfirmed: BigUint,
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub rewards: BigUint,
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub reserved: BigUint,
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub earn: BigUint,
    #[serde(with = "serde_serializers::biguint::string")]
    #[model(serialized_as = "BigIntValue")]
    pub withdrawable: BigUint,
    pub metadata: Option<BalanceMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default, Model)]
#[model(swift = "Equatable, Hashable, Sendable")]
#[serde(rename_all = "camelCase")]
pub struct BalanceMetadata {
    pub votes: u32,
    pub energy_available: u32,
    pub energy_total: u32,
    pub bandwidth_available: u32,
    pub bandwidth_total: u32,
    pub rewards_available_at: Option<DateTime>,
}

impl Balance {
    pub fn coin_balance(available: BigUint) -> Self {
        Self {
            available,
            frozen: BigUint::from(0u32),
            locked: BigUint::from(0u32),
            staked: BigUint::from(0u32),
            pending: BigUint::from(0u32),
            pending_unconfirmed: BigUint::from(0u32),
            rewards: BigUint::from(0u32),
            reserved: BigUint::from(0u32),
            earn: BigUint::from(0u32),
            withdrawable: BigUint::from(0u32),
            metadata: None,
        }
    }

    pub fn with_pending_unconfirmed(available: BigUint, pending_unconfirmed: BigUint) -> Self {
        Self {
            pending_unconfirmed,
            ..Self::coin_balance(available)
        }
    }

    pub fn with_reserved(available: BigUint, reserved: BigUint) -> Self {
        Self { reserved, ..Self::coin_balance(available) }
    }

    pub fn stake_balance(staked: BigUint, pending: BigUint, rewards: Option<BigUint>) -> Self {
        Self::stake_balance_with_metadata(staked, pending, rewards, None)
    }

    pub fn stake_balance_with_metadata(staked: BigUint, pending: BigUint, rewards: Option<BigUint>, metadata: Option<BalanceMetadata>) -> Self {
        Self {
            staked,
            pending,
            rewards: rewards.unwrap_or_else(|| BigUint::from(0u32)),
            metadata,
            ..Self::coin_balance(BigUint::from(0u32))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetBalanceChange {
    pub asset_id: AssetId,
    pub value: BigInt,
    pub created_at: DateTime,
}

impl AssetBalanceChange {
    pub fn combine(changes: impl IntoIterator<Item = Self>) -> Vec<Self> {
        changes
            .into_iter()
            .fold(HashMap::<_, BigInt>::new(), |mut values, change| {
                *values.entry((change.asset_id, change.created_at)).or_default() += change.value;
                values
            })
            .into_iter()
            .filter(|(_, value)| *value != BigInt::ZERO)
            .map(|((asset_id, created_at), value)| Self { asset_id, value, created_at })
            .collect()
    }

    pub fn totals(changes: &[Self]) -> HashMap<AssetId, BigInt> {
        changes.iter().fold(HashMap::new(), |mut totals, change| {
            *totals.entry(change.asset_id.clone()).or_default() += &change.value;
            totals
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Chain;

    #[test]
    fn test_balance_json_uses_decimal_strings() {
        let balance = Balance::with_pending_unconfirmed(BigUint::from(4_386_329_430u64), BigUint::from(12u32));
        let value = serde_json::to_value(&balance).unwrap();

        assert_eq!(
            value,
            json!({
                "available": "4386329430",
                "frozen": "0",
                "locked": "0",
                "staked": "0",
                "pending": "0",
                "pendingUnconfirmed": "12",
                "rewards": "0",
                "reserved": "0",
                "earn": "0",
                "withdrawable": "0",
                "metadata": null
            })
        );
        assert_eq!(serde_json::from_value::<Balance>(value).unwrap(), balance);
    }

    #[test]
    fn test_balance_constructors_leave_other_amounts_zero() {
        let zero = Balance::coin_balance(BigUint::ZERO);
        let metadata = BalanceMetadata { votes: 1, ..BalanceMetadata::default() };

        assert_eq!(
            Balance::with_pending_unconfirmed(BigUint::from(5u32), BigUint::from(2u32)),
            Balance {
                available: BigUint::from(5u32),
                pending_unconfirmed: BigUint::from(2u32),
                ..zero.clone()
            }
        );
        assert_eq!(
            Balance::with_reserved(BigUint::from(5u32), BigUint::from(2u32)),
            Balance {
                available: BigUint::from(5u32),
                reserved: BigUint::from(2u32),
                ..zero.clone()
            }
        );
        assert_eq!(
            Balance::stake_balance_with_metadata(BigUint::from(3u32), BigUint::from(4u32), Some(BigUint::from(1u32)), Some(metadata.clone())),
            Balance {
                staked: BigUint::from(3u32),
                pending: BigUint::from(4u32),
                rewards: BigUint::from(1u32),
                metadata: Some(metadata),
                ..zero.clone()
            }
        );
        assert_eq!(
            Balance::stake_balance(BigUint::from(3u32), BigUint::from(4u32), None),
            Balance {
                staked: BigUint::from(3u32),
                pending: BigUint::from(4u32),
                ..zero
            }
        );
    }

    #[test]
    fn test_address_balances_new() {
        let coin = AssetBalance::new_zero_balance(AssetId::from_chain(Chain::Monad));
        let token = AssetBalance::new_zero_balance(AssetId::from_token(Chain::Monad, "0x754704Bc059F8C67012fEd69BC8A327a5aafb603"));

        assert_eq!(
            AddressBalances::new(coin.clone(), None, Ok(vec![token.clone()])),
            AddressBalances {
                coin: coin.clone(),
                staking: None,
                assets: vec![token],
                assets_error: None,
            }
        );
        assert_eq!(
            AddressBalances::new(coin.clone(), None, Err("Alchemy: no endpoint is available (-32900)".into())),
            AddressBalances {
                coin,
                staking: None,
                assets: vec![],
                assets_error: Some("Alchemy: no endpoint is available (-32900)".to_string()),
            }
        );
    }
}
