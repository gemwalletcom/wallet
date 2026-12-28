use std::collections::{HashMap, HashSet};

use super::model::{GemNodeCheck, GemNodeSelection, GemNodeStatusState};
use crate::services::collections::unique_by;
use crate::services::service_status::GemLatencyStatus;
use primitives::Chain;
use primitives::Latency;
use primitives::NodeSyncStatus;
use primitives::SupportNode;
use primitives::node::{Node, NodeState};
use primitives::node_config::{self, NodePriority, NodeRegion};
use primitives::node_status::NodeStatus;
use url::Url;

const NODE_URL_SCHEME: &str = "https";

pub fn merge_nodes(default_nodes: Vec<Node>, stored_nodes: Vec<Node>) -> Vec<Node> {
    unique_by(default_nodes.into_iter().chain(stored_nodes), |node| node.url.clone())
}

pub fn is_default_node(url: &str, default_nodes: &[Node]) -> bool {
    default_nodes.iter().any(|node| node.url == url)
}

pub fn can_delete_node(chain: Chain, url: &str) -> bool {
    !is_default_node(url, &default_nodes(chain))
}

pub fn sorted_nodes(chain: Chain, nodes: Vec<Node>) -> Vec<Node> {
    let defaults = default_nodes(chain);
    let (default_nodes, added): (Vec<Node>, Vec<Node>) = nodes.into_iter().partition(|node| is_default_node(&node.url, &defaults));
    default_nodes.into_iter().chain(added).collect()
}

pub fn selected_node(chain: Chain, url: String, stored_nodes: Vec<Node>) -> Node {
    merge_nodes(default_nodes(chain), stored_nodes).into_iter().find(|node| node.url == url).unwrap_or_else(|| fallback_node(chain))
}

pub fn fallback_node(chain: Chain) -> Node {
    region_node(chain, NodeRegion::Us)
}

pub fn is_behind(chain: Chain, check: &GemNodeCheck, reference_block: Option<u64>) -> bool {
    match (check.latest_block_number, reference_block) {
        (Some(latest), Some(reference)) => latest.saturating_add(NodeSyncStatus::max_block_lag(chain)) < reference,
        _ => !check.is_in_sync,
    }
}

pub fn node_selections(nodes: Vec<Node>, selected_url: &str) -> Vec<GemNodeSelection> {
    nodes
        .into_iter()
        .map(|node| GemNodeSelection {
            host: node_host(&node.url),
            is_selected: node.url == selected_url,
            gem_node_flag: node_region(&node.url).map(|region| region.flag().to_string()),
            url: node.url,
        })
        .collect()
}

pub fn support_node(chain: Chain, url: &str) -> Option<SupportNode> {
    match node_region(url) {
        Some(NodeRegion::Us) => None,
        Some(NodeRegion::Eu) => Some(SupportNode::GemEu),
        Some(NodeRegion::Asia) => Some(SupportNode::GemAsia),
        None if is_default_node(url, &default_nodes(chain)) => Some(SupportNode::Public),
        None => Some(SupportNode::Custom),
    }
}

fn node_region(url: &str) -> Option<NodeRegion> {
    let url = Url::parse(url).ok()?;
    let host = url.host_str()?;
    NodeRegion::all().into_iter().find(|region| region.host() == host)
}

fn node_host(url: &str) -> String {
    Url::parse(url).ok().and_then(|parsed| parsed.host_str().map(str::to_string)).unwrap_or_else(|| url.to_string())
}

pub fn region_node(chain: Chain, region: NodeRegion) -> Node {
    Node {
        url: region.url(chain),
        status: NodeState::Active,
        priority: region.priority(),
    }
}

fn config_node(node: node_config::Node) -> Node {
    let (status, priority) = match node.priority {
        NodePriority::High => (NodeState::Active, 3),
        NodePriority::Medium => (NodeState::Active, 2),
        NodePriority::Low => (NodeState::Active, 1),
        NodePriority::Inactive => (NodeState::Inactive, 0),
    };
    Node { url: node.url, status, priority }
}

pub fn default_nodes(chain: Chain) -> Vec<Node> {
    NodeRegion::all()
        .into_iter()
        .map(|region| region_node(chain, region))
        .chain(node_config::get_nodes_for_chain(chain).into_iter().map(config_node))
        .collect()
}

pub fn node_url(input: &str) -> Option<String> {
    let input = input.trim().trim_end_matches('/');
    let candidate = match input.contains("://") {
        true => input.to_string(),
        false => format!("{NODE_URL_SCHEME}://{input}"),
    };
    let url = Url::parse(&candidate).ok()?;
    (url.scheme() == NODE_URL_SCHEME && url.host_str().is_some_and(is_valid_host)).then_some(candidate)
}

fn is_valid_host(host: &str) -> bool {
    host.contains('.') && host.split('.').all(|label| !label.is_empty())
}

pub fn websocket_url(url: &str) -> String {
    let base = url.trim_end_matches('/');
    let base = match base.strip_prefix("http") {
        Some(rest) => format!("ws{rest}"),
        None => base.to_string(),
    };
    match base.ends_with("/ws") {
        true => base,
        false => format!("{base}/ws"),
    }
}

pub fn latency_status(state: &GemNodeStatusState) -> GemLatencyStatus {
    match state {
        GemNodeStatusState::Loading => GemLatencyStatus::Loading,
        GemNodeStatusState::Error => GemLatencyStatus::Error,
        GemNodeStatusState::Result { latency, .. } => GemLatencyStatus::Result { latency: latency.clone() },
    }
}

pub fn node_status_state(status: Option<NodeStatus>) -> GemNodeStatusState {
    match status {
        Some(status) if status.latest_block_number.is_none_or(|value| value > 0) => GemNodeStatusState::Result {
            latest_block_number: status.latest_block_number,
            latency: Latency::from_milliseconds(status.latency_ms),
        },
        _ => GemNodeStatusState::Error,
    }
}

pub fn visible_statuses(nodes: &[GemNodeSelection], statuses: &HashMap<String, GemNodeStatusState>) -> HashMap<String, GemNodeStatusState> {
    let urls: HashSet<&str> = nodes.iter().map(|node| node.url.as_str()).collect();
    statuses.iter().filter(|(url, _)| urls.contains(url.as_str())).map(|(url, state)| (url.clone(), state.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_a_node_behind_the_gem_node_by_more_than_the_stale_lag_is_behind() {
        let lag = NodeSyncStatus::max_block_lag(Chain::Ethereum);
        let at = |block: u64, is_in_sync: bool| GemNodeCheck {
            latest_block_number: Some(block),
            is_in_sync,
            ..GemNodeCheck::mock()
        };

        assert!(!is_behind(Chain::Ethereum, &at(1_000, true), Some(1_000 + lag)));
        assert!(is_behind(Chain::Ethereum, &at(1_000, true), Some(1_000 + lag + 1)));
        assert!(!is_behind(Chain::Ethereum, &at(2_000, true), Some(1_000)), "a node ahead of the Gem node is not behind");
        assert!(!is_behind(Chain::Ethereum, &at(1_000, false), Some(1_000)), "the height decides, not the device clock");
        assert!(is_behind(Chain::Ethereum, &at(1_000, false), None), "without a Gem node answer the block age decides");
        assert!(!is_behind(Chain::Ethereum, &at(1_000, true), None));
    }

    #[test]
    fn test_latency_status_keeps_the_latency_and_drops_the_block_number() {
        let latency = primitives::Latency::from_milliseconds(440);
        let result = GemNodeStatusState::Result {
            latest_block_number: Some(12),
            latency: latency.clone(),
        };
        assert_eq!(latency_status(&result), GemLatencyStatus::Result { latency });
        assert_eq!(latency_status(&GemNodeStatusState::Loading), GemLatencyStatus::Loading);
        assert_eq!(latency_status(&GemNodeStatusState::Error), GemLatencyStatus::Error);
    }

    #[test]
    fn test_websocket_url_swaps_the_scheme_and_appends_the_path_once() {
        assert_eq!(websocket_url("https://rpc.hypercore.dev"), "wss://rpc.hypercore.dev/ws");
        assert_eq!(websocket_url("https://rpc.hypercore.dev/"), "wss://rpc.hypercore.dev/ws");
        assert_eq!(websocket_url("https://rpc.hypercore.dev/ws"), "wss://rpc.hypercore.dev/ws");
        assert_eq!(websocket_url("http://localhost:8545"), "ws://localhost:8545/ws");
        assert_eq!(websocket_url("wss://api.hyperliquid.xyz"), "wss://api.hyperliquid.xyz/ws");
    }

    #[test]
    fn test_node_url_requires_https_and_a_dotted_host() {
        assert_eq!(node_url("cloudflare-eth.com").as_deref(), Some("https://cloudflare-eth.com"));
        assert_eq!(node_url(" https://rpc.example.com/v1 ").as_deref(), Some("https://rpc.example.com/v1"));
        assert_eq!(node_url("https://tron.api.pocket.network/").as_deref(), Some("https://tron.api.pocket.network"));
        assert_eq!(node_url("http://cloudflare-eth.com"), None);
        assert_eq!(node_url("ws://rpc.example.com"), None);
        assert_eq!(node_url("https:///missing-host"), None);
        assert_eq!(node_url("localhost:8545"), None);
        assert_eq!(node_url("https://rpc..example.com"), None);
        assert_eq!(node_url("https://.."), None);
        assert_eq!(node_url("https://."), None);
        assert_eq!(node_url("rpc.example.com."), None);
        assert_eq!(node_url("not-a-url"), None);
        assert_eq!(node_url(""), None);
    }

    #[test]
    fn test_merge_nodes_keeps_defaults_first_and_drops_duplicate_urls() {
        let merged = merge_nodes(vec![Node::mock("https://a", 1)], vec![Node::mock("https://a", 5), Node::mock("https://b", 2)]);

        assert_eq!(merged.iter().map(|node| node.url.as_str()).collect::<Vec<_>>(), vec!["https://a", "https://b"]);
        assert_eq!(merged[0].priority, 1);
        assert!(is_default_node("https://a", &[Node::mock("https://a", 1)]));
        assert!(!is_default_node("https://b", &[Node::mock("https://a", 1)]));
    }

    #[test]
    fn test_the_selected_node_is_one_the_chain_offers_or_the_us_node() {
        let chain = Chain::Ethereum;
        let eu_url = NodeRegion::Eu.url(chain);
        let added = vec![Node::mock("https://added.example", 0)];

        assert_eq!(selected_node(chain, eu_url.clone(), vec![]).url, eu_url);
        assert_eq!(selected_node(chain, "https://added.example".to_string(), added.clone()).url, "https://added.example");
        assert_eq!(selected_node(chain, "https://removed.example".to_string(), added).url, NodeRegion::Us.url(chain), "a node the chain no longer offers");
    }

    #[test]
    fn test_node_region_from_url() {
        assert_eq!(node_region("https://gemnodes.com/bitcoin"), Some(NodeRegion::Us));
        assert_eq!(node_region("https://eu.gemnodes.com/ethereum"), Some(NodeRegion::Eu));
        assert_eq!(node_region("https://asia.gemnodes.com/solana"), Some(NodeRegion::Asia));
        assert_eq!(node_region("https://gemnodes.com.evil.example/bitcoin"), None);
        assert_eq!(node_region("invalid"), None);
    }

    #[test]
    fn test_a_gem_node_titles_by_flag_and_any_other_by_host() {
        use super::super::model::GemNodeRowTitle;
        let plain = GemNodeSelection {
            host: "rpc.example.com".into(),
            ..GemNodeSelection::mock("https://rpc.example.com")
        };
        let gem = GemNodeSelection {
            gem_node_flag: Some("\u{1f1fa}\u{1f1f8}".into()),
            ..plain.clone()
        };
        assert_eq!(plain.title(), GemNodeRowTitle::Host { host: "rpc.example.com".into() });
        assert_eq!(gem.title(), GemNodeRowTitle::GemNode { flag: "\u{1f1fa}\u{1f1f8}".into() });
    }

    #[test]
    fn test_only_a_finished_status_has_a_latest_block() {
        assert_eq!(GemNodeStatusState::Loading.latest_block(), None);
        assert_eq!(GemNodeStatusState::Error.latest_block(), None);
        assert_eq!(GemNodeStatusState::mock_result(42).latest_block(), Some(42));
    }

    #[test]
    fn test_node_selections_marks_the_url_and_not_the_host() {
        let nodes = vec![Node::mock("https://rpc.example.com/one", 1), Node::mock("https://rpc.example.com/two", 2)];
        let selections = node_selections(nodes, "https://rpc.example.com/two");
        let selected = selections.iter().filter(|selection| selection.is_selected).map(|selection| selection.url.as_str());

        assert_eq!(selections.iter().map(|selection| selection.host.as_str()).collect::<Vec<_>>(), vec!["rpc.example.com", "rpc.example.com"]);
        assert_eq!(selected.collect::<Vec<_>>(), vec!["https://rpc.example.com/two"]);
    }

    #[test]
    fn test_config_node_maps_priority_to_state() {
        let config = |priority: NodePriority| config_node(node_config::Node { url: "https://n".to_string(), priority });

        assert_eq!((config(NodePriority::High).status, config(NodePriority::High).priority), (NodeState::Active, 3));
        assert_eq!((config(NodePriority::Low).status, config(NodePriority::Low).priority), (NodeState::Active, 1));
        assert_eq!((config(NodePriority::Inactive).status, config(NodePriority::Inactive).priority), (NodeState::Inactive, 0));
    }

    #[test]
    fn test_only_added_nodes_can_be_deleted_and_defaults_sort_first() {
        let default_url = NodeRegion::Us.url(Chain::Ethereum);
        let added = Node::mock("https://added.example", 1);

        assert!(!can_delete_node(Chain::Ethereum, &default_url));
        assert!(can_delete_node(Chain::Ethereum, &added.url));

        let sorted = sorted_nodes(Chain::Ethereum, vec![added.clone(), Node::mock(&default_url, 3)]);
        assert_eq!(sorted.iter().map(|node| node.url.as_str()).collect::<Vec<_>>(), vec![default_url.as_str(), added.url.as_str()]);
    }

    #[test]
    fn test_node_status_state_accepts_an_absent_block_but_rejects_block_zero() {
        let reachable = NodeStatus {
            latest_block_number: Some(21_000_000),
            latency_ms: 120,
        };
        let blockless = NodeStatus { latest_block_number: None, latency_ms: 80 };
        let stalled = NodeStatus { latest_block_number: Some(0), latency_ms: 5 };

        assert_eq!(
            node_status_state(Some(reachable)),
            GemNodeStatusState::Result {
                latest_block_number: Some(21_000_000),
                latency: Latency::from_milliseconds(120),
            }
        );
        assert_eq!(
            node_status_state(Some(blockless)),
            GemNodeStatusState::Result {
                latest_block_number: None,
                latency: Latency::from_milliseconds(80),
            }
        );
        assert_eq!(node_status_state(Some(stalled)), GemNodeStatusState::Error, "a node at block zero has nothing to serve");
        assert_eq!(node_status_state(None), GemNodeStatusState::Error);
    }
}
