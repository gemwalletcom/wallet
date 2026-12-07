use crate::models::NodeStatus;
use crate::models::fee::GasPrice;
use primitives::{Chain, DateTime, FeePriority, FeeRate, GasPriceType, NodeSyncStatus};

pub fn map_gas_price_to_priorities(gas_price: &GasPrice) -> Result<Vec<FeeRate>, Box<dyn std::error::Error + Sync + Send>> {
    Ok(vec![FeeRate::new(FeePriority::Normal, GasPriceType::regular(gas_price.gas_price))])
}

pub fn map_node_status(status: &NodeStatus, now: DateTime) -> NodeSyncStatus {
    let sync_info = &status.sync_info;
    match sync_info.syncing {
        true => NodeSyncStatus::new(false, Some(sync_info.latest_block_height), Some(sync_info.latest_block_height)),
        false => NodeSyncStatus::from_block_time(Chain::Near, sync_info.latest_block_height, sync_info.latest_block_time, now),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::models::NodeSyncInfo;
    use crate::models::fee::GasPrice;
    use num_bigint::BigInt;
    use primitives::GasPriceType;

    #[test]
    fn test_the_protocol_gas_price_is_the_only_rate() {
        let gas_price = GasPrice { gas_price: 1000000000 };

        let result = map_gas_price_to_priorities(&gas_price).unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].priority, FeePriority::Normal);
        match &result[0].gas_price_type {
            GasPriceType::Regular { gas_price } => assert_eq!(gas_price, &BigInt::from(1000000000u64)),
            _ => panic!("Expected Regular gas price"),
        }
    }

    #[test]
    fn test_map_node_status() {
        let status: NodeStatus = serde_json::from_str(include_str!("../../testdata/status.json")).unwrap();
        let block_time = DateTime::parse_rfc3339("2026-12-03T00:13:33.979058Z").unwrap();
        let syncing = NodeStatus {
            sync_info: NodeSyncInfo { syncing: true, ..status.sync_info.clone() },
            ..status.clone()
        };
        let out_of_sync = NodeSyncStatus::new(false, Some(227288001), Some(227288001));

        assert_eq!(map_node_status(&status, block_time + Duration::from_secs(60)), NodeSyncStatus::synced(227288001));
        assert_eq!(map_node_status(&status, block_time + Duration::from_secs(600)), out_of_sync);
        assert_eq!(map_node_status(&syncing, block_time + Duration::from_secs(60)), out_of_sync);
    }
}
