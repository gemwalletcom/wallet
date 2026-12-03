use std::time::Duration;

use crate::models::{NodeStatus, TransactionsParams};
use num_bigint::BigInt;
use primitives::{Chain, DateTime, FeePriority, FeeRate, GasPriceType, NodeSyncStatus};

pub fn map_transaction_params_to_fee(params: &TransactionsParams) -> FeeRate {
    FeeRate::new(FeePriority::Normal, GasPriceType::regular(BigInt::from(params.min_fee)))
}

pub fn map_node_status(status: &NodeStatus, now: DateTime) -> NodeSyncStatus {
    let block_time = now - Duration::from_nanos(status.time_since_last_round);
    NodeSyncStatus::from_block_time(Chain::Algorand, status.last_round, block_time, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_transaction_params_to_fee() {
        let params = TransactionsParams {
            min_fee: 1000,
            genesis_id: "mainnet-v1.0".to_string(),
            genesis_hash: "hash".to_string(),
            last_round: 12345,
        };

        let result = map_transaction_params_to_fee(&params);
        assert_eq!(result.priority, FeePriority::Normal);

        match result.gas_price_type {
            GasPriceType::Regular { ref gas_price } => assert_eq!(*gas_price, BigInt::from(1000)),
            _ => panic!("Expected Regular gas price type"),
        }
    }

    #[test]
    fn test_map_node_status() {
        let status: NodeStatus = serde_json::from_str(include_str!("../../testdata/node_status.json")).unwrap();
        let now = DateTime::from_timestamp(1_800_000_000);
        let fresh = NodeStatus {
            time_since_last_round: 300_000_000_000,
            ..status.clone()
        };
        let stale = NodeStatus {
            time_since_last_round: 301_000_000_000,
            ..status.clone()
        };

        assert_eq!(map_node_status(&status, now), NodeSyncStatus::synced(67521990));
        assert_eq!(map_node_status(&fresh, now), NodeSyncStatus::synced(67521990));
        assert_eq!(map_node_status(&stale, now), NodeSyncStatus::new(false, Some(67521990), Some(67521990)));
    }
}
