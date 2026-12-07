use std::error::Error;

use primitives::{Chain, DateTime, NodeSyncStatus};

use crate::models::rpc::Block;

pub fn map_node_status(block: &Block, now: DateTime) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
    let block_time = block.timestamp().ok_or("missing block timestamp")?;
    Ok(NodeSyncStatus::from_block_time(Chain::Polkadot, block.number, block_time, now))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn test_map_node_status() {
        let block: Block = serde_json::from_str(include_str!("../../testdata/sidecar_asset_hub_block.json")).unwrap();
        let block_time = DateTime::from_timestamp_millis(1_795_684_848_000);
        let without_timestamp = Block { extrinsics: vec![], ..block.clone() };

        assert_eq!(map_node_status(&block, block_time + Duration::from_secs(300)).unwrap(), NodeSyncStatus::synced(23625107));
        assert_eq!(map_node_status(&block, block_time + Duration::from_secs(301)).unwrap(), NodeSyncStatus::new(false, Some(23625107), Some(23625107)));
        assert_eq!(map_node_status(&without_timestamp, block_time).unwrap_err().to_string(), "missing block timestamp");
    }
}
