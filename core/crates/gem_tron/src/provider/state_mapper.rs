use primitives::hex;
use primitives::{Chain, DateTime, NodeSyncStatus};
use std::error::Error;

use crate::models::Block;

pub fn map_node_status(block: &Block, now: DateTime) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
    let header = &block.block_header.raw_data;
    let block_time = DateTime::from_timestamp_millis(i64::try_from(header.timestamp)?);
    Ok(NodeSyncStatus::from_block_time(Chain::Tron, header.number, block_time, now))
}

pub fn map_chain_id(genesis_block_id: &str) -> Result<String, Box<dyn Error + Sync + Send>> {
    let chain_id: [u8; 4] = *hex::decode(genesis_block_id)?.last_chunk().ok_or("Tron genesis block id is too short")?;
    Ok(format!("0x{}", hex::encode(chain_id)))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn test_map_chain_id_takes_the_last_four_bytes_of_the_genesis_block() {
        assert_eq!(map_chain_id("00000000000000001ebf88508a03865c71d452e25f4d51194196a1d22b6653dc").unwrap(), Chain::Tron.network_id());
        assert!(map_chain_id("6653dc").is_err());
        assert!(map_chain_id("not-hex").is_err());
    }

    #[test]
    fn test_map_node_status() {
        let block: Block = serde_json::from_str(include_str!("../../testdata/block.json")).unwrap();
        let block_time = DateTime::from_timestamp_millis(1539295479000);

        assert_eq!(map_node_status(&block, block_time + Duration::from_secs(60)).unwrap(), NodeSyncStatus::synced(3111739));
        assert_eq!(map_node_status(&block, block_time + Duration::from_secs(600)).unwrap(), NodeSyncStatus::new(false, Some(3111739), Some(3111739)));
    }
}
