use std::error::Error;

use primitives::{BitcoinChain, DateTime, NodeSyncStatus};

use crate::models::block::BitcoinNodeInfo;
use crate::models::transaction::BitcoinUTXO;

trait BlockbookChain {
    fn blockbook_coin(self) -> &'static str;
}

impl BlockbookChain for BitcoinChain {
    fn blockbook_coin(self) -> &'static str {
        match self {
            BitcoinChain::Bitcoin => "Bitcoin",
            BitcoinChain::BitcoinCash => "Bcash",
            BitcoinChain::Litecoin => "Litecoin",
            BitcoinChain::Doge => "Dogecoin",
            BitcoinChain::Dash => "Dash",
            BitcoinChain::Zcash => "Zcash",
        }
    }
}

pub fn map_chain_id(chain: BitcoinChain, node_info: &BitcoinNodeInfo) -> Result<String, &'static str> {
    if node_info.blockbook.coin == chain.blockbook_coin() {
        Ok(chain.get_chain().network_id().to_string())
    } else {
        Err("Invalid Bitcoin chain")
    }
}

pub fn map_node_status(chain: BitcoinChain, node_info: &BitcoinNodeInfo, now: DateTime) -> NodeSyncStatus {
    let blockbook = &node_info.blockbook;
    let recent = blockbook.last_block_time.is_some_and(|block_time| NodeSyncStatus::is_recent(chain.get_chain(), block_time, now));

    NodeSyncStatus::new(blockbook.in_sync && recent, node_info.backend.blocks, Some(blockbook.best_height))
}

pub fn map_latest_block_number(node_info: &BitcoinNodeInfo) -> u64 {
    node_info.blockbook.best_height
}

pub fn map_utxo_count(utxos: &[BitcoinUTXO]) -> Result<usize, Box<dyn Error + Sync + Send>> {
    if utxos.is_empty() { Err("no UTXOs".into()) } else { Ok(utxos.len()) }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::models::block::BitcoinNodeInfo;
    use primitives::Chain;

    #[test]
    fn test_map_chain_id() {
        let bitcoin = BitcoinNodeInfo::mock("Bitcoin", true, 1, Some(1));
        assert_eq!(map_chain_id(BitcoinChain::Bitcoin, &bitcoin).unwrap(), Chain::Bitcoin.network_id());

        let bitcoin_cash = BitcoinNodeInfo::mock("Bcash", true, 1, Some(1));
        assert_eq!(map_chain_id(BitcoinChain::BitcoinCash, &bitcoin_cash).unwrap(), Chain::BitcoinCash.network_id());
        assert_eq!(map_chain_id(BitcoinChain::Bitcoin, &bitcoin_cash), Err("Invalid Bitcoin chain"));
    }

    #[test]
    fn test_map_node_status_needs_blockbook_sync_and_a_recent_block() {
        let now = DateTime::from_timestamp(1_800_000_000);
        let status = |in_sync, last_block_time| {
            let mut node_info = BitcoinNodeInfo::mock("Bitcoin", in_sync, 123, Some(456));
            node_info.blockbook.last_block_time = last_block_time;
            map_node_status(BitcoinChain::Bitcoin, &node_info, now)
        };

        assert_eq!(status(true, Some(now - Duration::from_secs(3_600))), NodeSyncStatus::new(true, Some(456), Some(123)));
        assert!(!status(false, Some(now)).in_sync);
        assert!(!status(true, Some(now - Duration::from_secs(6 * 3_600))).in_sync);
        assert!(!status(true, None).in_sync);
    }

    #[test]
    fn test_map_latest_block_number_returns_best_height() {
        let node_info = BitcoinNodeInfo::mock("Bitcoin", true, 1_000, Some(2_000));
        assert_eq!(map_latest_block_number(&node_info), 1_000);
    }

    #[test]
    fn test_map_utxo_count() {
        let utxos: Vec<BitcoinUTXO> = serde_json::from_str(include_str!("../../testdata/utxos_immature_coinbase.json")).unwrap();

        assert_eq!(map_utxo_count(&utxos).unwrap(), 3);
        assert_eq!(map_utxo_count(&[]).unwrap_err().to_string(), "no UTXOs");
    }
}
