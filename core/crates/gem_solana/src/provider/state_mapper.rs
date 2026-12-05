use gem_encoding::borsh::BorshDeserialize;
use primitives::{Chain, DateTime, NodeSyncStatus};
use std::error::Error;

use crate::models::{AccountData, Clock};

pub fn map_node_status(clock: Option<AccountData>, now: DateTime) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
    let clock = Clock::try_from_slice(&clock.ok_or("clock sysvar not available")?.decoded_data()?)?;
    Ok(NodeSyncStatus::from_block_time(Chain::Solana, clock.slot, DateTime::from_timestamp(clock.unix_timestamp), now))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::testkit::TEST_CLOCK_DATA;

    #[test]
    fn test_map_node_status() {
        let clock = AccountData {
            data: vec![TEST_CLOCK_DATA.to_string()],
            ..AccountData::mock()
        };
        let block_time = DateTime::from_timestamp(1_792_176_116);

        assert_eq!(map_node_status(Some(clock.clone()), block_time + Duration::from_secs(60)).unwrap(), NodeSyncStatus::synced(457_741_049));
        assert_eq!(map_node_status(Some(clock), block_time + Duration::from_secs(301)).unwrap(), NodeSyncStatus::new(false, Some(457_741_049), Some(457_741_049)));
        assert_eq!(map_node_status(None, block_time).unwrap_err().to_string(), "clock sysvar not available");
    }
}
