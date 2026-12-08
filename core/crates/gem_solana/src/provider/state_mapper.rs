use primitives::{Chain, DateTime, NodeSyncStatus};

use crate::models::Clock;

pub fn map_node_status(clock: Clock, now: DateTime) -> NodeSyncStatus {
    NodeSyncStatus::from_block_time(Chain::Solana, clock.slot, DateTime::from_timestamp(clock.unix_timestamp), now)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn test_map_node_status() {
        let block_time = DateTime::from_timestamp(1_792_176_116);

        assert_eq!(map_node_status(Clock::mock(), block_time + Duration::from_secs(60)), NodeSyncStatus::synced(457_741_049));
        assert_eq!(map_node_status(Clock::mock(), block_time + Duration::from_secs(301)), NodeSyncStatus::new(false, Some(457_741_049), Some(457_741_049)));
    }
}
