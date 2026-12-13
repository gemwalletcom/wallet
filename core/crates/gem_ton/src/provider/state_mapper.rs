use crate::models::Chainhead;
use primitives::{Chain, DateTime, NodeSyncStatus};
use std::error::Error;

pub fn map_chain_id(chainhead: &Chainhead) -> Option<String> {
    chainhead.last.global_id.map(|global_id| global_id.to_string())
}

pub fn map_node_status(chainhead: &Chainhead, now: DateTime) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
    let block_time = DateTime::from_timestamp(i64::try_from(chainhead.last.gen_utime)?);
    Ok(NodeSyncStatus::from_block_time(Chain::Ton, chainhead.last.seqno, block_time, now))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::models::{BlockInfo, Chainhead};

    #[test]
    fn test_map_node_status() {
        let chainhead = Chainhead {
            last: BlockInfo {
                seqno: 12345,
                global_id: Some(-239),
                gen_utime: 1_800_000_000,
            },
        };
        let block_time = DateTime::from_timestamp(1_800_000_000);

        assert_eq!(map_node_status(&chainhead, block_time + Duration::from_secs(60)).unwrap(), NodeSyncStatus::synced(12345));
        assert_eq!(map_node_status(&chainhead, block_time + Duration::from_secs(600)).unwrap(), NodeSyncStatus::new(false, Some(12345), Some(12345)));
    }
}
