mod broadcast;
mod node_check;
mod traffic;

use std::{sync::Arc, time::Duration};

use gem_tracing::path;
use http_server::HttpMetrics;
use metrics::{Counter, Family, Gauge, Histogram, LabelEncoder, LabelSet, MetricsRegistry, exponential_buckets};
use primitives::NodeStatusState;
use primitives::unix_seconds;

use crate::config::MetricsConfig;
use broadcast::BroadcastLabels;
use node_check::{NodeCheckLabels, NodeCheckOutcome};
use traffic::{ClientResponseLabels, CooldownLabels, EndpointLabels, FailoverLabels, ProxyLabels, RequestLabels, TrafficLabels, UpstreamLabels};

const UPSTREAM_LATENCY_BUCKETS: [f64; 9] = [25.0, 50.0, 100.0, 250.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0];

#[derive(Debug, Clone)]
pub struct Metrics {
    registry: Arc<MetricsRegistry>,
    http: HttpMetrics,
    source: String,
    requests: Family<RequestLabels, Counter>,
    responses: Family<ClientResponseLabels, Counter>,
    failovers: Family<FailoverLabels, Counter>,
    inflight: Family<TrafficLabels, Gauge>,
    upstream_latency: Family<UpstreamLabels, Histogram>,
    throttle_wait: Family<EndpointLabels, Histogram>,
    cooldowns: Family<CooldownLabels, NodeMonitorGauge>,
    proxy_available: Family<ProxyLabels, Gauge>,
    proxy_requests: Family<ProxyRequestLabels, Counter>,
    proxy_requests_by_method: Family<ProxyRequestByMethodLabels, Counter>,
    proxy_response_latency: Family<ResponseLabels, Histogram>,
    proxy_upstream_response_latency: Family<UpstreamResponseLabels, Histogram>,
    proxy_retries: Family<RetryLabels, Counter>,
    node_host_current: Family<NodeLabels, Gauge>,
    node_monitor: NodeMonitorMetrics,
    cache_hits: Family<CacheLabels, Counter>,
    cache_misses: Family<CacheLabels, Counter>,
    node_switches: Family<NodeSwitchLabels, Counter>,
    transaction_broadcasts: Family<BroadcastLabels, Counter>,
    transaction_broadcast_latency: Family<BroadcastLabels, Histogram>,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct ProxyRequestLabels {
    traffic: TrafficLabels,
    chain: String,
}

impl LabelSet for ProxyRequestLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.traffic.encode(encoder);
        encoder.add("chain", &self.chain);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct ProxyRequestByMethodLabels {
    traffic: TrafficLabels,
    chain: String,
    method: String,
}

impl LabelSet for ProxyRequestByMethodLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.traffic.encode(encoder);
        encoder.add("chain", &self.chain);
        encoder.add("method", &self.method);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct NodeLabels {
    traffic: TrafficLabels,
    chain: String,
    host: String,
}

impl LabelSet for NodeLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.traffic.encode(encoder);
        encoder.add("chain", &self.chain);
        encoder.add("host", &self.host);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct NodeMonitorCycleLabels {
    traffic: TrafficLabels,
    chain: String,
    trigger: String,
}

impl LabelSet for NodeMonitorCycleLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.traffic.encode(encoder);
        encoder.add("chain", &self.chain);
        encoder.add("trigger", &self.trigger);
    }
}

type NodeMonitorGauge = Gauge<u64>;

#[derive(Debug, Clone, Default)]
struct NodeMonitorMetrics {
    source: String,
    check_success: Family<NodeLabels, NodeMonitorGauge>,
    in_sync: Family<NodeLabels, NodeMonitorGauge>,
    latest_block: Family<NodeLabels, NodeMonitorGauge>,
    current_block: Family<NodeLabels, NodeMonitorGauge>,
    latency_milliseconds: Family<NodeLabels, NodeMonitorGauge>,
    last_check_timestamp_seconds: Family<NodeLabels, NodeMonitorGauge>,
    checks: Family<NodeCheckLabels, Counter>,
    cycles: Family<NodeMonitorCycleLabels, Counter>,
}

#[derive(Clone, Hash, PartialEq, Eq, Debug)]
struct ResponseLabels {
    traffic: TrafficLabels,
    chain: String,
    method: String,
    path: String,
    status: u16,
}

impl LabelSet for ResponseLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.traffic.encode(encoder);
        encoder.add("chain", &self.chain);
        encoder.add("method", &self.method);
        encoder.add("path", &self.path);
        encoder.add("status", &self.status);
    }
}

#[derive(Clone, Hash, PartialEq, Eq, Debug)]
struct UpstreamResponseLabels {
    traffic: TrafficLabels,
    chain: String,
    host: String,
    method: String,
    status: u16,
}

impl LabelSet for UpstreamResponseLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.traffic.encode(encoder);
        encoder.add("chain", &self.chain);
        encoder.add("host", &self.host);
        encoder.add("method", &self.method);
        encoder.add("status", &self.status);
    }
}

#[derive(Clone, Hash, PartialEq, Eq, Debug)]
struct RetryLabels {
    traffic: TrafficLabels,
    chain: String,
    host: String,
    reason: String,
}

impl LabelSet for RetryLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.traffic.encode(encoder);
        encoder.add("chain", &self.chain);
        encoder.add("host", &self.host);
        encoder.add("reason", &self.reason);
    }
}

#[derive(Clone, Hash, PartialEq, Eq, Debug)]
struct CacheLabels {
    traffic: TrafficLabels,
    chain: String,
    path: String,
}

impl LabelSet for CacheLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.traffic.encode(encoder);
        encoder.add("chain", &self.chain);
        encoder.add("path", &self.path);
    }
}

#[derive(Clone, Hash, PartialEq, Eq, Debug)]
struct NodeSwitchLabels {
    traffic: TrafficLabels,
    chain: String,
    old_host: String,
    new_host: String,
    reason: String,
}

impl LabelSet for NodeSwitchLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.traffic.encode(encoder);
        encoder.add("chain", &self.chain);
        encoder.add("old_host", &self.old_host);
        encoder.add("new_host", &self.new_host);
        encoder.add("reason", &self.reason);
    }
}

impl Metrics {
    pub fn new(config: MetricsConfig) -> Self {
        let requests = Family::<RequestLabels, Counter>::default();
        let responses = Family::<ClientResponseLabels, Counter>::default();
        let failovers = Family::<FailoverLabels, Counter>::default();
        let inflight = Family::<TrafficLabels, Gauge>::default();
        let upstream_latency = Family::<UpstreamLabels, Histogram>::new_with_constructor(|| Histogram::new(UPSTREAM_LATENCY_BUCKETS));
        let throttle_wait = Family::<EndpointLabels, Histogram>::new_with_constructor(|| Histogram::new(exponential_buckets(10.0, 2.0, 10)));
        let cooldowns = Family::<CooldownLabels, NodeMonitorGauge>::default();
        let proxy_available = Family::<ProxyLabels, Gauge>::default();
        let proxy_requests = Family::<ProxyRequestLabels, Counter>::default();
        let proxy_requests_by_method = Family::<ProxyRequestByMethodLabels, Counter>::default();
        let proxy_response_latency = Family::<ResponseLabels, Histogram>::new_with_constructor(|| Histogram::new(exponential_buckets(50.0, 2.0, 6)));
        let proxy_upstream_response_latency = Family::<UpstreamResponseLabels, Histogram>::new_with_constructor(|| Histogram::new(exponential_buckets(50.0, 2.0, 6)));
        let proxy_retries = Family::<RetryLabels, Counter>::default();
        let node_host_current = Family::<NodeLabels, Gauge>::default();
        let cache_hits = Family::<CacheLabels, Counter>::default();
        let cache_misses = Family::<CacheLabels, Counter>::default();
        let node_switches = Family::<NodeSwitchLabels, Counter>::default();

        let transaction_broadcasts = Family::<BroadcastLabels, Counter>::default();
        let transaction_broadcast_latency = Family::<BroadcastLabels, Histogram>::new_with_constructor(|| Histogram::new(exponential_buckets(50.0, 2.0, 12)));

        let mut registry = MetricsRegistry::with_prefix(&config.prefix);
        registry.register("requests", "Upstream requests", requests.clone());
        registry.register("responses", "Client responses", responses.clone());
        registry.register("failovers", "Endpoint failovers", failovers.clone());
        registry.register("inflight", "Requests currently being handled", inflight.clone());
        registry.register("upstream_latency_milliseconds", "Upstream response latency", upstream_latency.clone());
        registry.register("throttle_wait_milliseconds", "Time spent waiting for an endpoint rate limit", throttle_wait.clone());
        registry.register("cooldown_until_seconds", "Endpoint path cooldown expiry time", cooldowns.clone());
        registry.register("proxy_available", "Whether an outbound proxy passed its last check", proxy_available.clone());
        registry.register("proxy_requests", "Proxy requests by host", proxy_requests.clone());
        registry.register("proxy_requests_by_method", "Proxy requests by host and method (HTTP path or RPC method)", proxy_requests_by_method.clone());
        registry.register("proxy_response_latency", "Proxy responses by chain, method, path, and status", proxy_response_latency.clone());
        registry.register("proxy_upstream_response_latency", "Upstream proxy responses by host, path, method, and status", proxy_upstream_response_latency.clone());
        registry.register("proxy_retries", "Proxy retries by chain, upstream host, and reason", proxy_retries.clone());
        registry.register("node_host_current", "Node current host url", node_host_current.clone());
        let node_monitor = NodeMonitorMetrics::register(&mut registry, config.source.clone());
        registry.register("cache_hits", "Cache hits by host and path", cache_hits.clone());
        registry.register("cache_misses", "Cache misses by host and path", cache_misses.clone());
        registry.register("node_switches", "Node switches by chain", node_switches.clone());

        registry.register(
            "transaction_broadcasts",
            "Final broadcast outcomes after retries; success requires a decoded transaction identifier",
            transaction_broadcasts.clone(),
        );
        registry.register(
            "transaction_broadcast_latency_milliseconds",
            "End-to-end broadcast duration including retries in milliseconds",
            transaction_broadcast_latency.clone(),
        );

        let http = HttpMetrics::new();
        http.register(&mut registry);
        Self {
            http,
            transaction_broadcasts,
            transaction_broadcast_latency,
            registry: Arc::new(registry),
            source: config.source,
            requests,
            responses,
            failovers,
            inflight,
            upstream_latency,
            throttle_wait,
            cooldowns,
            proxy_available,
            proxy_requests,
            proxy_requests_by_method,
            proxy_response_latency,
            proxy_upstream_response_latency,
            proxy_retries,
            node_host_current,
            node_monitor,
            cache_hits,
            cache_misses,
            node_switches,
        }
    }

    pub fn add_proxy_request(&self, chain: &str, methods: &[String]) {
        self.proxy_requests
            .get_or_create(&ProxyRequestLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
            })
            .inc();

        for method in methods {
            let method = self.truncate_method(method);
            self.proxy_requests_by_method
                .get_or_create(&ProxyRequestByMethodLabels {
                    traffic: TrafficLabels::node(&self.source, chain),
                    chain: chain.to_string(),
                    method,
                })
                .inc();
        }
    }

    pub fn add_proxy_upstream_response(&self, chain: &str, method: &str, host: &str, status: u16, latency: u128) {
        let method = self.truncate_method(method);
        self.proxy_upstream_response_latency
            .get_or_create(&UpstreamResponseLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
                host: host.to_string(),
                method,
                status,
            })
            .observe(latency as f64);
    }

    pub fn add_proxy_response(&self, chain: &str, method: &str, path: &str, status: u16, latency: u128) {
        let path = path::redact(path);
        self.proxy_response_latency
            .get_or_create(&ResponseLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
                method: method.to_string(),
                path,
                status,
            })
            .observe(latency as f64);
    }

    pub fn add_proxy_retry(&self, chain: &str, host: &str, reason: &str) {
        self.proxy_retries
            .get_or_create(&RetryLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
                host: host.to_string(),
                reason: reason.to_string(),
            })
            .inc();
    }

    pub fn set_node_host_current(&self, chain: &str, host: &str) {
        self.node_host_current
            .get_or_create(&NodeLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
                host: host.to_string(),
            })
            .set(1);
    }

    pub fn move_node_host_current(&self, chain: &str, old_host: &str, new_host: &str) {
        self.node_host_current
            .get_or_create(&NodeLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
                host: old_host.to_string(),
            })
            .set(0);
        self.set_node_host_current(chain, new_host);
    }

    pub fn record_node_monitor_observation(&self, chain: &str, host: &str, state: &NodeStatusState, latency: Duration) {
        self.node_monitor.record_observation(chain, host, state, latency);
    }

    pub fn add_node_monitor_cycle(&self, chain: &str, trigger: &str) {
        self.node_monitor.add_cycle(chain, trigger);
    }

    pub fn add_cache_hit(&self, chain: &str, path: &str) {
        let path = path::redact(path);
        self.cache_hits
            .get_or_create(&CacheLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
                path,
            })
            .inc();
    }

    pub fn add_cache_miss(&self, chain: &str, path: &str) {
        let path = path::redact(path);
        self.cache_misses
            .get_or_create(&CacheLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
                path,
            })
            .inc();
    }

    pub(crate) fn record_cache_hit(&self, source: &str, group: &str, service: &str, path: &str) {
        self.cache_hits
            .get_or_create(&CacheLabels {
                traffic: TrafficLabels::new(source, group, service),
                chain: String::new(),
                path: path::redact(path),
            })
            .inc();
    }

    pub(crate) fn record_cache_miss(&self, source: &str, group: &str, service: &str, path: &str) {
        self.cache_misses
            .get_or_create(&CacheLabels {
                traffic: TrafficLabels::new(source, group, service),
                chain: String::new(),
                path: path::redact(path),
            })
            .inc();
    }

    pub fn add_node_switch(&self, chain: &str, old_host: &str, new_host: &str, reason: &str) {
        self.node_switches
            .get_or_create(&NodeSwitchLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
                old_host: old_host.to_string(),
                new_host: new_host.to_string(),
                reason: reason.to_string(),
            })
            .inc();
    }

    pub fn get_metrics(&self) -> String {
        self.registry.encode()
    }

    pub fn http(&self) -> &HttpMetrics {
        &self.http
    }

    fn truncate_method(&self, method: &str) -> String {
        if method.contains('/') { path::redact(method) } else { method.to_string() }
    }
}

impl NodeMonitorMetrics {
    fn record_observation(&self, chain: &str, host: &str, state: &NodeStatusState, latency: Duration) {
        let labels = NodeLabels {
            traffic: TrafficLabels::node(&self.source, chain),
            chain: chain.to_string(),
            host: host.to_string(),
        };
        let outcome = NodeCheckOutcome::from(state);
        let (latest_block, current_block) = match state {
            NodeStatusState::Healthy(status) => (status.latest_block_number.or(status.current_block_number), status.current_block_number.or(status.latest_block_number)),
            NodeStatusState::Error { .. } => (None, None),
        };

        self.checks.get_or_create(&NodeCheckLabels { node: labels.clone(), outcome }).inc();
        self.check_success.get_or_create(&labels).set(u64::from(outcome != NodeCheckOutcome::Failed));
        self.in_sync.get_or_create(&labels).set(u64::from(outcome == NodeCheckOutcome::InSync));
        if let Some(block) = latest_block {
            self.latest_block.get_or_create(&labels).set(block);
        }
        if let Some(block) = current_block {
            self.current_block.get_or_create(&labels).set(block);
        }
        self.latency_milliseconds.get_or_create(&labels).set(latency.as_millis().try_into().unwrap_or(u64::MAX));
        if let Ok(timestamp) = unix_seconds() {
            self.last_check_timestamp_seconds.get_or_create(&labels).set(timestamp);
        }
    }

    fn add_cycle(&self, chain: &str, trigger: &str) {
        self.cycles
            .get_or_create(&NodeMonitorCycleLabels {
                traffic: TrafficLabels::node(&self.source, chain),
                chain: chain.to_string(),
                trigger: trigger.to_string(),
            })
            .inc();
    }

    fn register(registry: &mut MetricsRegistry, source: String) -> Self {
        let metrics = Self { source, ..Self::default() };

        registry.register("node_monitor_check_success", "Whether the last node monitor check completed successfully", metrics.check_success.clone());
        registry.register("node_monitor_in_sync", "Whether the node was in sync at the last monitor check", metrics.in_sync.clone());
        registry.register("node_monitor_latest_block", "Latest block reported by the node monitor", metrics.latest_block.clone());
        registry.register("node_monitor_current_block", "Current block reported by the node monitor", metrics.current_block.clone());
        registry.register("node_monitor_latency_milliseconds", "Duration of the last node monitor check in milliseconds", metrics.latency_milliseconds.clone());
        registry.register("node_monitor_last_check_timestamp_seconds", "Unix timestamp of the last node monitor check", metrics.last_check_timestamp_seconds.clone());
        registry.register("node_monitor_checks", "Node monitor checks by outcome", metrics.checks.clone());
        registry.register("node_monitor_cycles", "Node monitor cycles by trigger", metrics.cycles.clone());

        metrics
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MetricsConfig;
    use primitives::NodeSyncStatus;

    #[test]
    fn test_truncate_method() {
        let m = Metrics::new(MetricsConfig {
            prefix: "test".to_string(),
            ..MetricsConfig::mock()
        });

        assert_eq!(m.truncate_method("eth_getBlockByNumber"), "eth_getBlockByNumber");
        assert_eq!(m.truncate_method("eth_getBalance"), "eth_getBalance");
        assert_eq!(m.truncate_method("/api/v1/blocks/by_height/12345"), "/api/v1/blocks/by_height/:number");
        assert_eq!(m.truncate_method("/v1/verylongsegmentthatisgreaterthan20characters"), "/v1/:value");
    }

    #[test]
    fn test_records_response_once_and_retries_separately() {
        let metrics = Metrics::new(MetricsConfig {
            prefix: "test".to_string(),
            ..MetricsConfig::mock()
        });

        metrics.add_proxy_response("tron", "POST", "/wallet/getaccount?visible=true", 200, 123);
        metrics.add_proxy_retry("tron", "api.trongrid.io", "status=429");

        let encoded = metrics.get_metrics();
        assert_eq!(
            encoded.lines().filter(|line| line.starts_with("test_proxy_response_latency_count{")).collect::<Vec<_>>(),
            vec!["test_proxy_response_latency_count{source=\"public\",group=\"tron\",service=\"tron\",chain=\"tron\",method=\"POST\",path=\"/wallet/getaccount\",status=\"200\"} 1"]
        );
        assert_eq!(
            encoded.lines().filter(|line| line.starts_with("test_proxy_retries_total{")).collect::<Vec<_>>(),
            vec!["test_proxy_retries_total{source=\"public\",group=\"tron\",service=\"tron\",chain=\"tron\",host=\"api.trongrid.io\",reason=\"status=429\"} 1"]
        );
    }

    #[test]
    fn test_moves_current_node_host() {
        let metrics = Metrics::new(MetricsConfig {
            prefix: "test".to_string(),
            ..MetricsConfig::mock()
        });

        metrics.set_node_host_current("thorchain", "thornode.ninerealms.com");
        metrics.move_node_host_current("thorchain", "thornode.ninerealms.com", "gateway.liquify.com");

        let encoded = metrics.get_metrics();
        let mut hosts = encoded.lines().filter(|line| line.starts_with("test_node_host_current{")).collect::<Vec<_>>();
        hosts.sort();
        assert_eq!(
            hosts,
            vec![
                "test_node_host_current{source=\"public\",group=\"cosmos\",service=\"thorchain\",chain=\"thorchain\",host=\"gateway.liquify.com\"} 1",
                "test_node_host_current{source=\"public\",group=\"cosmos\",service=\"thorchain\",chain=\"thorchain\",host=\"thornode.ninerealms.com\"} 0"
            ]
        );
    }

    #[test]
    fn test_failed_check_keeps_last_block() {
        let metrics = Metrics::new(MetricsConfig {
            prefix: "test".to_string(),
            ..MetricsConfig::mock()
        });

        metrics.record_node_monitor_observation("ton", "toncenter.com", &NodeStatusState::healthy(NodeSyncStatus::synced(100)), Duration::ZERO);
        metrics.record_node_monitor_observation("ton", "toncenter.com", &NodeStatusState::error("timeout"), Duration::ZERO);

        let encoded = metrics.get_metrics();
        assert_eq!(
            encoded
                .lines()
                .filter(|line| line.starts_with("test_node_monitor_latest_block{") || line.starts_with("test_node_monitor_check_success{"))
                .collect::<Vec<_>>(),
            vec![
                "test_node_monitor_check_success{source=\"public\",group=\"ton\",service=\"ton\",chain=\"ton\",host=\"toncenter.com\"} 0",
                "test_node_monitor_latest_block{source=\"public\",group=\"ton\",service=\"ton\",chain=\"ton\",host=\"toncenter.com\"} 100"
            ]
        );
    }
}
