use date_time::deserialize_option_datetime_from_millis;
use primitives::DateTime;
#[cfg(feature = "rpc")]
use primitives::Resource;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronAccountRequest {
    pub address: String,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronAccount {
    pub balance: Option<u64>,
    pub address: Option<String>,
    pub owner_permission: Option<TronAccountOwnerPermission>,
    pub active_permission: Option<Vec<TronAccountPermission>>,
    pub votes: Option<Vec<TronVote>>,
    #[serde(rename = "frozenV2")]
    pub frozen_v2: Option<Vec<TronFrozen>>,
    #[serde(rename = "unfrozenV2")]
    pub unfrozen_v2: Option<Vec<TronUnfrozen>>,
    #[serde(default, deserialize_with = "deserialize_option_datetime_from_millis")]
    pub latest_withdraw_time: Option<DateTime>,
}

impl TronAccount {
    pub fn is_staking(&self) -> bool {
        self.frozen_v2.as_deref().is_some_and(|items| items.iter().any(|item| item.amount > 0)) || self.unfrozen_v2.as_deref().is_some_and(|items| items.iter().any(|item| item.unfreeze_amount > 0)) || self.votes.is_some()
    }

    pub fn is_new(&self) -> bool {
        self.address.as_deref().is_none_or(str::is_empty)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronAccountPermission {
    pub id: Option<u64>,
    pub threshold: u64,
    pub keys: Option<Vec<TronAccountPermissionKey>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronAccountPermissionKey {
    pub address: String,
    pub weight: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronAccountOwnerPermission {
    pub threshold: Option<u64>,
    pub keys: Option<Vec<TronAccountPermissionKey>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TronAccountUsage {
    #[serde(default)]
    pub free_net_used: u64,
    #[serde(default)]
    pub free_net_limit: u64,
    #[serde(rename = "NetUsed", default)]
    pub net_used: u64,
    #[serde(rename = "NetLimit", default)]
    pub net_limit: u64,
    #[serde(rename = "EnergyUsed", default)]
    pub energy_used: u64,
    #[serde(rename = "EnergyLimit", default)]
    pub energy_limit: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronVote {
    pub vote_address: String,
    pub vote_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronFrozen {
    #[serde(rename = "type")]
    pub frozen_type: Option<String>,
    #[serde(default)]
    pub amount: u64,
}

impl TronFrozen {
    #[cfg(feature = "rpc")]
    pub(crate) fn resource(&self) -> Option<Resource> {
        match self.frozen_type.as_deref() {
            None => Some(Resource::Bandwidth),
            Some(resource) => resource.parse().ok(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronUnfrozen {
    #[serde(default)]
    pub unfreeze_amount: u64,
    #[serde(default, deserialize_with = "deserialize_option_datetime_from_millis")]
    pub unfreeze_expire_time: Option<DateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TronReward {
    pub reward: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_new() {
        assert!(serde_json::from_str::<TronAccount>("{}").unwrap().is_new());
        assert!(serde_json::from_str::<TronAccount>(r#"{"address":""}"#).unwrap().is_new());
        assert!(!serde_json::from_str::<TronAccount>(r#"{"address":"TJoSEwEqt7cT3TUwmEoUYnYs5cZR3xSukM"}"#).unwrap().is_new());
    }
}
