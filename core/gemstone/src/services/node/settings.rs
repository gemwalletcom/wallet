use std::sync::Arc;

use primitives::Chain;

use super::model::{GemAddNodeError, GemExplorerRow, GemNodeCheck, GemNodeSelection, GemNodeStatusState};
use super::rules;
use super::session::{GemAddNodeSession, GemNodeListSession};
use crate::gateway::GemGateway;
use crate::services::error::GemServiceError;
use crate::services::explorer::GemExplorerService;
use crate::services::node::GemNodeService;

#[derive(uniffi::Object)]
pub struct GemChainSettingsService {
    nodes: Arc<GemNodeService>,
    explorer: Arc<GemExplorerService>,
    gateway: Arc<GemGateway>,
}

#[uniffi::export]
impl GemChainSettingsService {
    #[uniffi::constructor]
    pub fn new(nodes: Arc<GemNodeService>, explorer: Arc<GemExplorerService>, gateway: Arc<GemGateway>) -> Self {
        Self { nodes, explorer, gateway }
    }

    pub fn explorer_rows(&self, chain: Chain) -> Vec<GemExplorerRow> {
        let selected = self.explorer.get_explorer_name(chain);
        self.explorer.get_explorers(chain).into_iter().map(|name| GemExplorerRow { is_selected: name == selected, name }).collect()
    }

    pub fn set_explorer_name(&self, chain: Chain, name: String) -> Result<(), GemServiceError> {
        self.explorer.set_explorer_name(chain, name)
    }

    pub async fn nodes(&self, chain: Chain) -> Result<Vec<GemNodeSelection>, GemServiceError> {
        let nodes = self.nodes.get_nodes(chain).await?;
        let selected_url = self.nodes.node_url(chain);
        Ok(rules::node_selections(rules::sorted_nodes(chain, nodes), &selected_url))
    }

    pub async fn select_node(&self, chain: Chain, url: String) -> Result<(), GemServiceError> {
        self.nodes.select_node(chain, url).await
    }

    pub async fn delete_node(&self, chain: Chain, url: String) -> Result<(), GemServiceError> {
        self.nodes.delete_node(chain, url).await
    }

    pub async fn add_node(&self, chain: Chain, url: String) -> Result<(), GemServiceError> {
        self.nodes.add_node(chain, url.clone()).await?;
        self.nodes.select_node(chain, url).await
    }

    pub async fn node_status(&self, chain: Chain, url: String) -> GemNodeStatusState {
        rules::node_status_state(self.gateway.get_node_status(chain, &url).await.ok())
    }

    pub fn new_node_list_session(&self, chain: Chain) -> GemNodeListSession {
        GemNodeListSession::new(chain)
    }

    pub fn new_add_node_session(&self, chain: Chain) -> GemAddNodeSession {
        GemAddNodeSession::new(chain)
    }

    pub async fn check_node(&self, chain: Chain, url: String) -> Result<GemNodeCheck, GemAddNodeError> {
        let url = rules::node_url(&url).ok_or(GemAddNodeError::InvalidUrl)?;
        let reference_url = rules::fallback_node(chain).url;
        let (check, reference) = futures::join!(self.gateway.check_node(chain, &url), self.gateway.get_node_status(chain, &reference_url));
        let check = check?;
        let reference_block = reference.ok().and_then(|status| status.latest_block_number);
        if rules::is_behind(chain, &check, reference_block) {
            return Err(GemAddNodeError::OutOfSync);
        }
        Ok(check)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use primitives::{DateTime, NodeSyncStatus};
    use serde_json::{Value, json};

    use crate::alien::{AlienError, AlienProvider, AlienResponse, AlienTarget};
    use crate::services::assets::testkit::MemoryAssetStore;
    use crate::services::node::testkit::MemoryNodeStore;
    use crate::services::preferences::testkit::MemoryPreferencesStore;
    use crate::testkit::EmptyPreferences;

    const ADDED_URL: &str = "https://added.example";
    const TIP: u64 = 21_000_000;

    #[derive(Debug, Clone, Copy)]
    struct EvmNode {
        latest_block: u64,
        latest_block_age_secs: i64,
    }

    impl EvmNode {
        fn network() -> Self {
            Self {
                latest_block: TIP,
                latest_block_age_secs: 12,
            }
        }

        fn result(&self, request: &Value) -> Value {
            match request["method"].as_str().unwrap() {
                "eth_chainId" => json!("0x1"),
                "eth_blockNumber" => json!(format!("{:#x}", self.latest_block)),
                "eth_getBlockByNumber" => {
                    let timestamp = DateTime::now().timestamp() - self.latest_block_age_secs;
                    json!({ "number": format!("{:#x}", self.latest_block), "timestamp": format!("{timestamp:#x}") })
                }
                method => panic!("unexpected {method}"),
            }
        }
    }

    #[derive(Debug)]
    struct EvmNodes(HashMap<String, EvmNode>);

    #[async_trait::async_trait]
    impl AlienProvider for EvmNodes {
        async fn request(&self, target: AlienTarget) -> Result<Arc<AlienResponse>, AlienError> {
            let node = self.0.iter().find(|(url, _)| target.url.starts_with(url.as_str())).map(|(_, node)| *node).ok_or(AlienError::Offline)?;
            let body: Value = serde_json::from_slice(target.body.as_deref().unwrap()).unwrap();
            let response = json!({ "jsonrpc": "2.0", "id": body["id"], "result": node.result(&body) });
            Ok(Arc::new(AlienResponse::new(Some(200), HashMap::new(), serde_json::to_vec(&response).unwrap())))
        }
    }

    fn check_added_node(added: EvmNode) -> Result<GemNodeCheck, GemAddNodeError> {
        check_node(EvmNodes(HashMap::from([(rules::fallback_node(Chain::Ethereum).url, EvmNode::network()), (ADDED_URL.to_string(), added)])))
    }

    fn check_node(nodes: EvmNodes) -> Result<GemNodeCheck, GemAddNodeError> {
        let preferences = Arc::new(MemoryPreferencesStore::default());
        let node_service = Arc::new(GemNodeService::new(Arc::new(MemoryNodeStore::default()), preferences.clone()));
        let gateway = Arc::new(GemGateway::new(Arc::new(nodes), node_service.clone(), preferences, Arc::new(EmptyPreferences), Arc::new(MemoryAssetStore::default())));
        let service = GemChainSettingsService::new(node_service, Arc::new(GemExplorerService::mock()), gateway);
        futures::executor::block_on(service.check_node(Chain::Ethereum, ADDED_URL.to_string()))
    }

    #[test]
    fn test_a_node_on_the_network_tip_can_be_added() {
        let check = check_added_node(EvmNode::network()).unwrap();

        assert_eq!(check.latest_block_number, Some(TIP));
        assert!(check.is_in_sync);
    }

    #[test]
    fn test_a_copy_of_the_network_that_stopped_weeks_ago_cannot_be_added() {
        let stale = EvmNode {
            latest_block: TIP - 280_000,
            latest_block_age_secs: 39 * 24 * 60 * 60,
        };

        assert!(matches!(check_added_node(stale), Err(GemAddNodeError::OutOfSync)));
    }

    #[test]
    fn test_a_fork_with_fresh_blocks_far_behind_the_network_cannot_be_added() {
        let fork = EvmNode {
            latest_block: TIP - 280_000,
            latest_block_age_secs: 60,
        };

        assert!(matches!(check_added_node(fork), Err(GemAddNodeError::OutOfSync)));
    }

    #[test]
    fn test_a_node_a_few_blocks_behind_can_be_added() {
        let lagging = EvmNode {
            latest_block: TIP - NodeSyncStatus::max_block_lag(Chain::Ethereum),
            ..EvmNode::network()
        };

        assert!(check_added_node(lagging).is_ok());
    }

    #[test]
    fn test_exactly_one_explorer_row_is_selected_and_it_follows_the_stored_name() {
        let service = GemChainSettingsService::mock();
        let rows = service.explorer_rows(Chain::Ethereum);
        let names: Vec<String> = rows.iter().map(|row| row.name.clone()).collect();

        assert_eq!(names, service.explorer.get_explorers(Chain::Ethereum));
        assert_eq!(rows.iter().filter(|row| row.is_selected).count(), 1);

        let other = names.last().unwrap().clone();
        service.set_explorer_name(Chain::Ethereum, other.clone()).unwrap();
        let selected: Vec<String> = service.explorer_rows(Chain::Ethereum).into_iter().filter(|row| row.is_selected).map(|row| row.name).collect();

        assert_eq!(selected, vec![other]);
    }

    #[test]
    fn test_a_node_on_the_tip_can_be_added_when_the_phone_clock_is_off() {
        let check = check_added_node(EvmNode {
            latest_block_age_secs: 60 * 60,
            ..EvmNode::network()
        })
        .unwrap();

        assert!(!check.is_in_sync);
    }

    #[test]
    fn test_without_the_gem_node_an_old_latest_block_cannot_be_added() {
        let stale = EvmNode {
            latest_block_age_secs: 39 * 24 * 60 * 60,
            ..EvmNode::network()
        };

        assert!(matches!(check_node(EvmNodes(HashMap::from([(ADDED_URL.to_string(), stale)]))), Err(GemAddNodeError::OutOfSync)));
        assert!(check_node(EvmNodes(HashMap::from([(ADDED_URL.to_string(), EvmNode::network())]))).is_ok());
    }
}
