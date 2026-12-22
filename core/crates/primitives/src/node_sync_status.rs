use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Chain, DateTime};

const STALE_BLOCK_AGE_FLOOR: Duration = Duration::from_secs(300);
const STALE_BLOCK_COUNT: u32 = 30;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeSyncStatus {
    pub in_sync: bool,
    pub latest_block_number: Option<u64>,
    pub current_block_number: Option<u64>,
}

impl NodeSyncStatus {
    pub fn new(in_sync: bool, latest_block_number: Option<u64>, current_block_number: Option<u64>) -> Self {
        Self {
            in_sync,
            latest_block_number,
            current_block_number,
        }
    }

    pub fn in_sync() -> Self {
        Self::new(true, None, None)
    }

    pub fn synced(block: u64) -> Self {
        Self::new(true, Some(block), Some(block))
    }

    pub fn from_block_time(chain: Chain, block: u64, block_time: DateTime, now: DateTime) -> Self {
        Self::new(Self::is_recent(chain, block_time, now), Some(block), Some(block))
    }

    pub fn is_recent(chain: Chain, block_time: DateTime, now: DateTime) -> bool {
        now - block_time <= Self::max_block_age(chain)
    }

    pub fn max_block_lag(chain: Chain) -> u64 {
        let block_time = u128::from(chain.block_time().max(1));
        u64::try_from(Self::max_block_age(chain).as_millis() / block_time).unwrap_or(u64::MAX)
    }

    fn max_block_age(chain: Chain) -> Duration {
        STALE_BLOCK_AGE_FLOOR.max(Duration::from_millis(u64::from(chain.block_time())) * STALE_BLOCK_COUNT)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum NodeStatusState {
    Healthy(NodeSyncStatus),
    Error { message: String },
}

impl NodeStatusState {
    pub fn healthy(status: NodeSyncStatus) -> Self {
        Self::Healthy(status)
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::Error { message: message.into() }
    }

    pub fn is_healthy(&self) -> bool {
        match self {
            Self::Healthy(status) => status.in_sync,
            Self::Error { .. } => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_block_time() {
        let now = DateTime::from_timestamp(1_800_000_000);
        let out_of_sync = NodeSyncStatus::new(false, Some(10), Some(10));

        assert_eq!(NodeSyncStatus::from_block_time(Chain::Ethereum, 10, now - Duration::from_secs(360), now), NodeSyncStatus::synced(10));
        assert_eq!(NodeSyncStatus::from_block_time(Chain::Ethereum, 10, now - Duration::from_secs(361), now), out_of_sync);
        assert_eq!(NodeSyncStatus::from_block_time(Chain::Base, 10, now - Duration::from_secs(300), now), NodeSyncStatus::synced(10));
        assert_eq!(NodeSyncStatus::from_block_time(Chain::Base, 10, now - Duration::from_secs(301), now), out_of_sync);
        assert_eq!(NodeSyncStatus::from_block_time(Chain::Base, 10, now + Duration::from_secs(5), now), NodeSyncStatus::synced(10));
    }

    #[test]
    fn test_max_block_lag() {
        assert_eq!(NodeSyncStatus::max_block_lag(Chain::Ethereum), 30);
        assert_eq!(NodeSyncStatus::max_block_lag(Chain::Bitcoin), 30);
        assert_eq!(NodeSyncStatus::max_block_lag(Chain::Solana), 1382);
    }
}
