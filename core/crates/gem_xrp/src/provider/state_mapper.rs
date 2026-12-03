use std::error::Error;

use primitives::{Chain, DateTime, NodeSyncStatus};

use crate::XRP_EPOCH_OFFSET_SECONDS;
use crate::models::rpc::LedgerInfo;

pub fn map_validated_ledger_index(ledger_info: &LedgerInfo) -> Result<u64, Box<dyn Error + Sync + Send>> {
    if !ledger_info.validated {
        return Err("XRP RPC returned an unvalidated ledger".into());
    }
    Ok(ledger_info.ledger_index)
}

pub fn map_node_status(ledger_info: &LedgerInfo, now: DateTime) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
    let close_time = DateTime::from_timestamp(XRP_EPOCH_OFFSET_SECONDS + ledger_info.ledger.close_time);
    Ok(NodeSyncStatus::from_block_time(Chain::Xrp, map_validated_ledger_index(ledger_info)?, close_time, now))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn test_map_validated_ledger_index() {
        let unvalidated = LedgerInfo { validated: false, ..LedgerInfo::mock() };

        assert_eq!(map_validated_ledger_index(&LedgerInfo::mock()).unwrap(), 80123456);
        assert_eq!(map_validated_ledger_index(&unvalidated).unwrap_err().to_string(), "XRP RPC returned an unvalidated ledger");
    }

    #[test]
    fn test_map_node_status() {
        let close_time = DateTime::from_timestamp(XRP_EPOCH_OFFSET_SECONDS + 849571480);
        let unvalidated = LedgerInfo { validated: false, ..LedgerInfo::mock() };

        assert_eq!(map_node_status(&LedgerInfo::mock(), close_time + Duration::from_secs(60)).unwrap(), NodeSyncStatus::synced(80123456));
        assert_eq!(map_node_status(&LedgerInfo::mock(), close_time + Duration::from_secs(600)).unwrap(), NodeSyncStatus::new(false, Some(80123456), Some(80123456)));
        assert_eq!(map_node_status(&unvalidated, close_time).unwrap_err().to_string(), "XRP RPC returned an unvalidated ledger");
    }
}
