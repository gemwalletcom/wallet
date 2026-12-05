use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub block_header: BlockHeader,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockHeader {
    pub raw_data: BlockHeaderData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockHeaderData {
    pub number: u64,
    pub version: u64,
    #[serde(rename = "txTrieRoot")]
    pub tx_trie_root: String,
    pub witness_address: String,
    #[serde(rename = "parentHash")]
    pub parent_hash: String,
    pub timestamp: u64,
}
