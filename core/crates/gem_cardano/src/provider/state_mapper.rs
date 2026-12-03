use primitives::{Chain, DateTime, NodeSyncStatus};

use crate::models::BlockData;

pub fn map_node_status(tip: &BlockData, now: DateTime) -> NodeSyncStatus {
    let block = &tip.cardano.tip;
    NodeSyncStatus::from_block_time(Chain::Cardano, block.number, block.forged_at, now)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::models::{Block, BlockTip};

    #[test]
    fn test_map_node_status() {
        let forged_at = DateTime::from_timestamp(1_800_000_000);
        let tip = BlockData {
            cardano: BlockTip {
                tip: Block {
                    number: 14278695,
                    slot_no: 204690460,
                    forged_at,
                },
            },
        };

        assert_eq!(map_node_status(&tip, forged_at + Duration::from_secs(60)), NodeSyncStatus::synced(14278695));
        assert_eq!(map_node_status(&tip, forged_at + Duration::from_secs(1200)), NodeSyncStatus::new(false, Some(14278695), Some(14278695)));
    }
}
