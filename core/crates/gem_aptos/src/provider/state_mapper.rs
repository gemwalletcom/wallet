use crate::models::Ledger;
use primitives::{Chain, DateTime, NodeSyncStatus};

pub fn map_node_status(ledger: &Ledger, now: DateTime) -> NodeSyncStatus {
    NodeSyncStatus::from_block_time(Chain::Aptos, ledger.block_height, ledger.ledger_timestamp, now)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn test_map_node_status() {
        let ledger_timestamp = DateTime::from_timestamp_micros(1759855099031447);
        let ledger = Ledger {
            chain_id: 1,
            block_height: 987654321,
            epoch: 13156,
            ledger_timestamp,
        };

        assert_eq!(map_node_status(&ledger, ledger_timestamp + Duration::from_secs(60)), NodeSyncStatus::synced(987654321));
        assert_eq!(map_node_status(&ledger, ledger_timestamp + Duration::from_secs(600)), NodeSyncStatus::new(false, Some(987654321), Some(987654321)));
    }
}
