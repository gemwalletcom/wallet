use primitives::DateTime;
use serde::{Deserialize, Serialize};

use crate::models::Transaction;

type Int = u64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BitcoinNodeInfo {
    pub blockbook: BitcoinBlockbook,
    pub backend: BitcoinBackend,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BitcoinBlockbook {
    pub coin: String,
    pub in_sync: bool,
    pub best_height: Int,
    pub last_block_time: Option<DateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BitcoinBackend {
    pub blocks: Option<Int>,
    pub consensus: Option<Consensus>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Consensus {
    pub nextblock: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub page: u64,
    pub total_pages: u64,
    pub txs: Vec<Transaction>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_node_info_deserializes_without_blocks() {
        let info: BitcoinNodeInfo = serde_json::from_str(include_str!("../../testdata/node_info_no_blocks.json")).unwrap();
        assert_eq!(info.backend.blocks, None);
        assert_eq!(info.backend.consensus.unwrap().nextblock, "77190ad9");
    }
}
