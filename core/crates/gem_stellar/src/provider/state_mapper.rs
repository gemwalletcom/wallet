use std::error::Error;

use primitives::{Chain, DateTime, NodeSyncStatus};

use crate::models::NodeStatus;

pub fn map_node_status(status: &NodeStatus, now: DateTime) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
    let closed_at = status.history_latest_ledger_closed_at.ok_or("missing history_latest_ledger_closed_at")?;
    Ok(NodeSyncStatus::from_block_time(Chain::Stellar, u64::try_from(status.ingest_latest_ledger)?, closed_at, now))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn test_map_node_status() {
        let status: NodeStatus = serde_json::from_str(include_str!("../../testdata/node_status.json")).unwrap();
        let closed_at = DateTime::from_timestamp(1_796_256_212);
        let missing_time = NodeStatus {
            history_latest_ledger_closed_at: None,
            ..status.clone()
        };

        assert_eq!(map_node_status(&status, closed_at + Duration::from_secs(300)).unwrap(), NodeSyncStatus::synced(65794019));
        assert_eq!(map_node_status(&status, closed_at + Duration::from_secs(301)).unwrap(), NodeSyncStatus::new(false, Some(65794019), Some(65794019)));
        assert_eq!(map_node_status(&missing_time, closed_at).unwrap_err().to_string(), "missing history_latest_ledger_closed_at");
    }
}
