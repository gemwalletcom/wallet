use primitives::{Chain, DateTime, NodeSyncStatus};
use std::error::Error;

use crate::rpc::proto::GetServiceInfoResponse;

pub(crate) fn map_service_chain_identifier(service_info: GetServiceInfoResponse) -> Result<String, Box<dyn Error + Sync + Send>> {
    if service_info.chain.as_deref() == Some("mainnet") {
        return Ok(Chain::Sui.network_id().to_string());
    }

    Ok(service_info.chain_id.ok_or("missing Sui chain id")?)
}

pub(crate) fn map_latest_checkpoint(service_info: GetServiceInfoResponse) -> Result<u64, Box<dyn Error + Sync + Send>> {
    Ok(service_info.checkpoint_height.ok_or("missing Sui checkpoint height")?)
}

pub fn map_node_status(service_info: GetServiceInfoResponse, now: DateTime) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
    let checkpoint_time = DateTime::from_timestamp_millis(service_info.timestamp.as_ref().ok_or("missing Sui checkpoint timestamp")?.millis());
    Ok(NodeSyncStatus::from_block_time(Chain::Sui, map_latest_checkpoint(service_info)?, checkpoint_time, now))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::rpc::proto::Timestamp;

    #[test]
    fn test_map_service_chain_identifier() {
        let service_info = GetServiceInfoResponse {
            chain: Some("mainnet".to_string()),
            chain_id: Some("grpc-mainnet-genesis-digest".to_string()),
            ..Default::default()
        };
        assert_eq!(map_service_chain_identifier(service_info).unwrap(), Chain::Sui.network_id());

        let testnet = "sui-testnet-chain-id";
        let service_info = GetServiceInfoResponse {
            chain: Some("testnet".to_string()),
            chain_id: Some(testnet.to_string()),
            ..Default::default()
        };
        assert_eq!(map_service_chain_identifier(service_info).unwrap(), testnet);
    }

    #[test]
    fn test_map_latest_checkpoint() {
        let service_info = GetServiceInfoResponse {
            checkpoint_height: Some(98765),
            ..Default::default()
        };
        assert_eq!(map_latest_checkpoint(service_info).unwrap(), 98765);
        assert_eq!(map_latest_checkpoint(GetServiceInfoResponse::default()).unwrap_err().to_string(), "missing Sui checkpoint height");
    }

    #[test]
    fn test_map_node_status() {
        let service_info = GetServiceInfoResponse {
            checkpoint_height: Some(98765),
            timestamp: Some(Timestamp { seconds: 1_800_000_000, nanos: 0 }),
            ..Default::default()
        };
        let without_timestamp = GetServiceInfoResponse { timestamp: None, ..service_info.clone() };
        let checkpoint_time = DateTime::from_timestamp(1_800_000_000);

        assert_eq!(map_node_status(service_info.clone(), checkpoint_time + Duration::from_secs(60)).unwrap(), NodeSyncStatus::synced(98765));
        assert_eq!(map_node_status(service_info, checkpoint_time + Duration::from_secs(600)).unwrap(), NodeSyncStatus::new(false, Some(98765), Some(98765)));
        assert_eq!(map_node_status(without_timestamp, checkpoint_time).unwrap_err().to_string(), "missing Sui checkpoint timestamp");
    }
}
