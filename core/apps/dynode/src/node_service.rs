use std::{
    collections::HashMap,
    iter,
    sync::Arc,
    time::{Duration, Instant},
};

use bytes::Bytes;
use chain_providers::BroadcastProviders;
use futures::future::join_all;
use gem_tracing::{DurationMs, info_with_fields, log_with_fields, path};
use http_server::method_label;
use primitives::{Chain, ResponseError, ResponseResult, response::ErrorDetail};
use reqwest::StatusCode;
use serde_json::Value;
use tokio::sync::RwLock;

use self::batch::BatchPart;
use self::error::NodeServiceError;
use self::upstream::Upstream;
use crate::BoxError;
use crate::attempts::{Attempts, Event};
use crate::cache::CacheStatus;
use crate::cache::RequestCache;
use crate::config::{ChainConfig, ChainTypesConfig, HeadersConfig, MonitoringConfig, REJECTED_ROUTE, Refusal, RetryConfig, Url};
use crate::failure_reason::FailureReason;
use crate::jsonrpc_types::{JsonRpcErrorResponse, RequestType};
use crate::metrics::Metrics;
use crate::monitoring::NodeMonitor;
use crate::proxy::constants::JSON_CONTENT_TYPE;
use crate::proxy::proxy_request::ProxyRequest;
use crate::proxy::request_url::BroadcastUpstream;
use crate::proxy::{ProxyRequestService, ProxyResponse, response_log};
use crate::webhook::DynodeBroadcastWebhookClient;

mod batch;
mod error;
mod upstream;

struct UpstreamAttempt<'a> {
    index: usize,
    upstream: Upstream<'a>,
    remote_host: String,
    result: Result<ProxyResponse, BoxError>,
    broadcast_upstream: Option<BroadcastUpstream>,
    elapsed: Duration,
}

pub struct NodeService {
    pub(crate) chains: HashMap<Chain, ChainConfig>,
    nodes: Arc<RwLock<HashMap<Chain, Url>>>,
    metrics: Arc<Metrics>,
    chain_types: ChainTypesConfig,
    retry_config: RetryConfig,
    proxy: ProxyRequestService,
    broadcast_providers: Arc<BroadcastProviders>,
    node_monitor: NodeMonitor,
}

impl NodeService {
    pub fn new(
        chains: HashMap<Chain, ChainConfig>,
        metrics: Metrics,
        client: reqwest::Client,
        chain_types: ChainTypesConfig,
        cache: RequestCache,
        retry_config: RetryConfig,
        headers_config: HeadersConfig,
        broadcast_webhook: DynodeBroadcastWebhookClient,
        monitoring_config: MonitoringConfig,
    ) -> Self {
        let nodes = chains.values().filter_map(|config| config.urls.first().cloned().map(|url| (config.chain, url))).collect();

        metrics.initialize_transaction_broadcasts(chains.keys().copied());
        let broadcast_providers = Arc::new(BroadcastProviders::from_chains(chains.keys().copied()));
        let chain_headers = chains.keys().map(|chain| (*chain, chain_types.headers(*chain, &headers_config))).collect();
        let proxy = ProxyRequestService::new(metrics.clone(), cache, client, headers_config, chain_headers, broadcast_webhook, Arc::clone(&broadcast_providers), retry_config.clone());
        let nodes = Arc::new(RwLock::new(nodes));
        let metrics = Arc::new(metrics);
        let node_monitor = NodeMonitor::new(chains.values().cloned(), Arc::clone(&nodes), Arc::clone(&metrics), monitoring_config);

        Self {
            chains,
            nodes,
            metrics,
            chain_types,
            retry_config,
            proxy,
            broadcast_providers,
            node_monitor,
        }
    }

    pub fn start_monitoring(&mut self) {
        self.node_monitor.start();
    }

    pub async fn proxy_request(&self, request: &ProxyRequest) -> Result<ProxyResponse, BoxError> {
        let chain = request.chain;
        let _inflight = self.metrics.track_node_inflight(chain);
        let route = self.route(request);
        let mut broadcast_upstream = None;
        let parts = route.as_ref().ok().and_then(|_| self.batch_parts(request));
        let result = match (&route, parts) {
            (Ok(route), Some(parts)) => self.proxy_batch_parts(request, &parts, route).await,
            (Ok(route), None) => self.proxy_request_to_node(request, route, &mut broadcast_upstream).await,
            (Err(refusal), _) => Self::request_not_allowed_response(request, refusal),
        };
        let is_relay_answer = result.is_ok() && broadcast_upstream.as_ref().is_some_and(|upstream| upstream.relay);
        if request.is_broadcast(&self.broadcast_providers) && !is_relay_answer {
            let remote_host = broadcast_upstream.as_ref().map_or("unknown", |upstream| upstream.host.as_str());
            self.metrics.record_transaction_broadcast(request, &result, &self.broadcast_providers, remote_host);
        }
        let (status, cache) = result.as_ref().map_or((StatusCode::INTERNAL_SERVER_ERROR.as_u16(), CacheStatus::Miss), |response| (response.status, response.cache_status()));
        let route = route.as_deref().unwrap_or(REJECTED_ROUTE);
        self.metrics.record_node_response(chain, route, status, cache);
        if let Ok(response) = &result {
            self.metrics.add_proxy_response(chain.as_ref(), method_label(&request.method), route, response.status, request.elapsed().as_millis());
        }
        match self.chain_types.response_fields(chain, request.request_type()) {
            Some(fields) => result.map(|response| response.keep_fields(&fields)),
            None => result,
        }
    }

    fn route(&self, request: &ProxyRequest) -> Result<String, Refusal> {
        let chain_config = self.get_chain_config(request).map_err(|_| Refusal::Chain)?;
        self.chain_types.route(chain_config, request.request_type())
    }

    fn batch_parts(&self, request: &ProxyRequest) -> Option<Vec<BatchPart>> {
        BatchPart::split(request, self.get_chain_config(request).ok()?)
    }

    async fn proxy_batch_parts(&self, request: &ProxyRequest, parts: &[BatchPart], route: &str) -> Result<ProxyResponse, BoxError> {
        let responses = join_all(parts.iter().map(|part| async move { self.proxy_request_to_node(&part.request, route, &mut None).await })).await;
        BatchPart::merge(request, parts, &responses)
    }

    async fn proxy_request_to_node(&self, request: &ProxyRequest, route: &str, broadcast_upstream: &mut Option<BroadcastUpstream>) -> Result<ProxyResponse, BoxError> {
        let chain_config = self.get_chain_config(request)?;
        let Some(urls) = self.request_urls(chain_config).await else {
            return self.node_not_found_response(request);
        };
        let upstreams = Upstream::plan(request, chain_config, &urls, &self.retry_config);
        if let ([upstream], [_]) = (upstreams.as_slice(), urls.as_slice()) {
            let url = upstream.request_url(request, chain_config)?;
            return self.proxy.forward_request(request, &url, route, broadcast_upstream).await;
        }

        let retry_enabled = self.retry_config.enabled;
        let mut pending = upstreams.into_iter().enumerate();
        let Some((index, first)) = pending.next() else {
            return self.log_and_create_error_response(request, None, NodeServiceError::UpstreamsFailed, None);
        };
        let backup = first.request(chain_config).backup.filter(|_| request.is_read(&self.broadcast_providers));
        let start = |next| self.start_attempt(request, chain_config, route, next);
        let (original_host, attempt) = start((index, first));
        let mut attempts = Attempts::new(attempt, backup);
        let mut held: Option<ProxyResponse> = None;
        let mut last_error: Option<FailureReason> = None;
        let mut last_error_data: Option<Value> = None;

        while let Some(event) = attempts.next().await {
            let (reason, failed_host) = match event {
                Event::Backup => (FailureReason::Slow, original_host.clone()),
                Event::Finished(attempt) => {
                    *broadcast_upstream = attempt.broadcast_upstream;
                    let reason = match attempt.result {
                        Ok(response) => {
                            let retry_error = self.retry_config.retries(response.status, &response.body);
                            if !response.is_from_cache() {
                                self.report_active_node(attempt.upstream, request.chain, retry_error.then_some(FailureReason::Status(response.status)));
                            }
                            if !retry_error {
                                if attempt.index == 0 || !attempts.is_running() {
                                    return Ok(response);
                                }
                                if response.is_success() {
                                    self.report_active_node(first, request.chain, Some(FailureReason::Slow));
                                    return Ok(response);
                                }
                                held = Some(response);
                                continue;
                            }

                            let upstream_data = serde_json::from_slice::<Value>(&response.body).ok();
                            if !retry_enabled {
                                return self.log_and_create_error_response(request, Some(attempt.remote_host.as_str()), NodeServiceError::UpstreamStatus(response.status), upstream_data);
                            }
                            last_error_data = upstream_data;
                            FailureReason::Status(response.status)
                        }
                        Err(error) => {
                            let reason = FailureReason::from_error(error.as_ref());
                            self.report_active_node(attempt.upstream, request.chain, Some(reason));
                            if !retry_enabled {
                                return Err(error);
                            }

                            let rpc_methods = request.request_type().rpc_method(route);
                            let error_detail = FailureReason::error_detail(error.as_ref());
                            info_with_fields!(
                                "Upstream error",
                                id = request.id.as_str(),
                                chain = request.chain.as_ref(),
                                remote_host = attempt.remote_host.as_str(),
                                method = request.method.as_str(),
                                rpc_method = rpc_methods.as_str(),
                                error = reason.to_string(),
                                error_detail = error_detail.as_str(),
                                duration = DurationMs(attempt.elapsed),
                            );
                            reason
                        }
                    };
                    last_error = Some(reason);
                    if attempts.is_running() {
                        continue;
                    }
                    if let Some(response) = held.take() {
                        return Ok(response);
                    }
                    (reason, attempt.remote_host)
                }
            };
            let Some(next) = pending.next() else {
                continue;
            };
            let reason = reason.to_string();
            let (remote_host, attempt) = start(next);
            self.metrics.add_proxy_retry(request.chain.as_ref(), &failed_host, &reason);
            self.metrics.record_node_failover(request.chain, &failed_host, route, &reason);
            info_with_fields!(
                "Retry attempt",
                id = request.id.as_str(),
                chain = request.chain.as_ref(),
                attempt = next.0 + 1,
                remote_host = remote_host.as_str(),
                reason = reason.as_str(),
                original_host = original_host.as_str(),
                failed_host = failed_host.as_str(),
            );
            attempts.push(attempt);
        }

        if let Some(error) = last_error {
            info_with_fields!(
                &NodeServiceError::UpstreamsFailed.to_string(),
                id = request.id.as_str(),
                chain = request.chain.as_ref(),
                method = request.method.as_str(),
                uri = request.path.as_str(),
                error = error.to_string(),
                duration = DurationMs(request.elapsed()),
            );
        }
        self.log_and_create_error_response(request, None, NodeServiceError::UpstreamsFailed, last_error_data)
    }

    fn start_attempt<'a>(&'a self, request: &'a ProxyRequest, chain_config: &ChainConfig, route: &'a str, (index, upstream): (usize, Upstream<'a>)) -> (String, impl Future<Output = UpstreamAttempt<'a>>) {
        let url = upstream.request_url(request, chain_config);
        let remote_host = url.as_ref().ok().and_then(|url| url.url.host_str()).unwrap_or("unknown").to_string();
        (remote_host.clone(), async move {
            let started = Instant::now();
            let mut broadcast_upstream = None;
            let result = match url {
                Ok(url) => self.proxy.forward_request(request, &url, route, &mut broadcast_upstream).await,
                Err(error) => Err(error.into()),
            };
            UpstreamAttempt {
                index,
                upstream,
                remote_host,
                result,
                broadcast_upstream,
                elapsed: started.elapsed(),
            }
        })
    }

    fn report_active_node(&self, upstream: Upstream, chain: Chain, failure: Option<FailureReason>) {
        if let Some(url) = upstream.active_node() {
            self.node_monitor.report(chain, url, failure);
        }
    }

    fn get_chain_config(&self, request: &ProxyRequest) -> Result<&ChainConfig, NodeServiceError> {
        self.chains.get(&request.chain).ok_or(NodeServiceError::ChainNotConfigured(request.chain))
    }

    async fn request_urls(&self, chain_config: &ChainConfig) -> Option<Vec<Url>> {
        if chain_config.urls.is_empty() {
            return None;
        }
        if chain_config.urls.len() == 1 {
            return Some(vec![chain_config.urls[0].clone()]);
        }

        let current_node = self.nodes.read().await.get(&chain_config.chain).cloned()?;
        Some(Self::get_ordered_urls(&chain_config.urls, &current_node))
    }

    fn node_not_found_response(&self, request: &ProxyRequest) -> Result<ProxyResponse, BoxError> {
        self.log_and_create_error_response(request, None, NodeServiceError::NodeNotFound, None)
    }

    fn request_not_allowed_response(request: &ProxyRequest, refusal: &Refusal) -> Result<ProxyResponse, BoxError> {
        let error = NodeServiceError::RequestNotAllowed;
        let error_message = error.to_string();
        let status = error.status();
        let request_type = request.request_type();
        let methods = request_type.rpc_method(&request_type.route());
        let uri = path::redact(&request.path);
        let reason = refusal.to_string();
        info_with_fields!(
            error_message.as_str(),
            id = request.id.as_str(),
            chain = request.chain.as_ref(),
            method = request.method.as_str(),
            uri = uri.as_str(),
            user_agent = request.user_agent.as_str(),
            request = methods.as_str(),
            reason = reason.as_str(),
        );

        let body = Bytes::from(serde_json::to_vec(&ResponseResult::<()>::error(error_message))?);

        Ok(ProxyResponse::with_content_type(status.as_u16(), body, JSON_CONTENT_TYPE).with_proxy_headers(request.id.as_str(), request.elapsed(), CacheStatus::Miss))
    }

    fn get_ordered_urls(urls: &[Url], current: &Url) -> Vec<Url> {
        iter::once(current.clone()).chain(urls.iter().filter(|url| *url != current).cloned()).collect()
    }

    fn log_and_create_error_response(&self, request: &ProxyRequest, host: Option<&str>, error: NodeServiceError, upstream_data: Option<Value>) -> Result<ProxyResponse, BoxError> {
        let error_message = error.to_string();
        let request_id = request.id.as_str();
        let chain = request.chain.as_ref();
        let uri = request.path.as_str();
        let method = request.method.as_str();
        let remote_host = host.unwrap_or("none");
        let duration = DurationMs(request.elapsed());
        let status = error.status().as_u16();
        log_with_fields!(
            response_log(status),
            "Proxy response",
            id = request_id,
            chain = chain,
            remote_host = remote_host,
            method = method,
            uri = uri,
            status = status,
            error = error_message.as_str(),
            duration = duration,
        );

        let response_latency = request.elapsed();

        let response = match request.request_type() {
            RequestType::JsonRpc(_) => serde_json::to_value(JsonRpcErrorResponse::new(&error_message))?,
            RequestType::Regular { .. } => serde_json::to_value(ResponseError {
                error: ErrorDetail { message: error_message, data: upstream_data },
            })?,
        };

        let body = Bytes::from(serde_json::to_vec(&response)?);

        Ok(ProxyResponse::with_content_type(status, body, JSON_CONTENT_TYPE).with_proxy_headers(request.id.as_str(), response_latency, CacheStatus::Miss))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::Router;
    use primitives::Chain;
    use reqwest::Method;
    use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue};
    use serde_json::json;
    use tokio::time::timeout;

    use super::*;
    use crate::config::{AllowlistConfig, ErrorMatcherConfig, Override, RPC_ROUTE, UpstreamRequestConfig};
    use crate::testkit::server_mock::{serve, spawn_node, spawn_slow_node};

    #[test]
    fn test_ordered_urls_retry_in_list_order_after_current() {
        let urls = ["https://a", "https://b", "https://c", "https://d"].map(Url::mock);

        assert_eq!(NodeService::get_ordered_urls(&urls, &Url::mock("https://c")), ["https://c", "https://a", "https://b", "https://d"].map(Url::mock));
        assert_eq!(NodeService::get_ordered_urls(&urls, &Url::mock("https://a")), urls);
    }

    #[tokio::test]
    async fn test_broadcast_metrics_count_final_response_without_webhook() {
        let service = NodeService::mock(ChainConfig {
            urls: vec![],
            ..ChainConfig::mock(Chain::Ethereum)
        });
        let prefix = "dynode_transaction_broadcasts_total{";
        let before = service.metrics.get_metrics();
        let initial = before.lines().filter(|line| line.starts_with(prefix)).collect::<Vec<_>>();
        assert_eq!(initial.len(), 2);
        assert!(initial.iter().all(|line| line.ends_with(" 0")));

        service.proxy_request(&ProxyRequest::mock_jsonrpc(Chain::Ethereum, "eth_chainId")).await.unwrap();
        service.proxy_request(&ProxyRequest::mock_jsonrpc(Chain::Ethereum, "eth_sendRawTransaction")).await.unwrap();
        let encoded = service.metrics.get_metrics();
        assert_eq!(
            encoded.lines().filter(|line| line.starts_with(prefix) && !line.ends_with(" 0")).collect::<Vec<_>>(),
            vec!["dynode_transaction_broadcasts_total{source=\"public\",group=\"evm\",service=\"ethereum\",chain=\"ethereum\",outcome=\"failure\"} 1"]
        );
    }

    #[tokio::test]
    async fn test_broadcast_upstream_tracks_final_attempt_override_and_relay() {
        for (urls, override_url, expected) in [
            (vec![], None, None),
            (vec!["http://127.0.0.1:9/secret-key"], None, Some("127.0.0.1")),
            (vec!["http://127.0.0.1:9"], Some("http://localhost:9/secret-key"), Some("127.0.0.1")),
            (vec!["http://127.0.0.1:9/secret-key", "http://localhost:9/other-key"], None, Some("localhost")),
            (vec!["http://127.0.0.1:9/secret-key", "http://localhost:9/other-key", "http://localhost:9/third-key"], None, Some("localhost")),
            (vec!["http://127.0.0.1:9/secret-key", "http://127.0.0.1:9/other-key"], Some("http://localhost:9/override-key"), Some("127.0.0.1")),
        ] {
            let config = ChainConfig {
                urls: urls.into_iter().map(Url::mock).collect(),
                overrides: override_url.map(|url| {
                    vec![Override {
                        call: Some("eth_sendRawTransaction".to_string()),
                        path: None,
                        url: url.to_string(),
                        headers: None,
                        fallback: true,
                        relay: false,
                        request: Default::default(),
                    }]
                }),
                ..ChainConfig::mock(Chain::Ethereum)
            };
            let service = NodeService {
                retry_config: RetryConfig::mock(),
                ..NodeService::mock(config)
            };
            let request = ProxyRequest::mock_jsonrpc(Chain::Ethereum, "eth_sendRawTransaction");
            let mut broadcast_upstream = None;
            let _ = service.proxy_request_to_node(&request, RPC_ROUTE, &mut broadcast_upstream).await;
            assert_eq!(broadcast_upstream, expected.map(|host| BroadcastUpstream { host: host.to_string(), relay: false }));
        }

        let relay = NodeService::mock(ChainConfig {
            urls: vec![Url {
                relay: true,
                ..Url::mock("http://127.0.0.1:9")
            }],
            ..ChainConfig::mock(Chain::Ethereum)
        });
        let request = ProxyRequest::mock_jsonrpc(Chain::Ethereum, "eth_sendRawTransaction");
        let mut broadcast_upstream = None;
        let _ = relay.proxy_request_to_node(&request, RPC_ROUTE, &mut broadcast_upstream).await;
        assert_eq!(broadcast_upstream, Some(BroadcastUpstream { host: "127.0.0.1".to_string(), relay: true }));
    }

    #[tokio::test]
    async fn test_relay_broadcast_counts_only_when_the_relay_does_not_answer() {
        let prefix = "dynode_transaction_broadcasts_total{";
        let counted = |service: &NodeService| service.metrics.get_metrics().lines().filter(|line| line.starts_with(prefix) && !line.ends_with(" 0")).count();
        let request = ProxyRequest::mock_jsonrpc(Chain::Ethereum, "eth_sendRawTransaction");

        let answered = NodeService::mock(ChainConfig {
            urls: vec![Url {
                relay: true,
                ..Url::mock(&spawn_node("relay").await)
            }],
            ..ChainConfig::mock(Chain::Ethereum)
        });
        let _ = answered.proxy_request(&request).await;
        assert_eq!(counted(&answered), 0);

        let unreachable = NodeService::mock(ChainConfig {
            urls: vec![Url {
                relay: true,
                ..Url::mock("http://127.0.0.1:9")
            }],
            ..ChainConfig::mock(Chain::Ethereum)
        });
        let _ = unreachable.proxy_request(&request).await;
        assert_eq!(counted(&unreachable), 1);
    }

    fn with_backup(urls: Vec<Url>) -> NodeService {
        NodeService {
            retry_config: RetryConfig::mock(),
            ..NodeService::mock(ChainConfig {
                urls,
                request: UpstreamRequestConfig {
                    backup: Some(Duration::from_millis(50)),
                    ..Default::default()
                },
                ..ChainConfig::mock(Chain::Ethereum)
            })
        }
    }

    async fn block_number(service: &NodeService) -> Value {
        let request = ProxyRequest::mock_jsonrpc(Chain::Ethereum, "eth_blockNumber");
        let response = timeout(Duration::from_secs(5), service.proxy_request_to_node(&request, RPC_ROUTE, &mut None)).await.unwrap().unwrap();
        serde_json::from_slice::<Value>(&response.body).unwrap()["result"].clone()
    }

    #[tokio::test]
    async fn test_slow_read_answers_from_the_faster_node() {
        let service = with_backup(vec![Url::mock(&spawn_slow_node("slow", Duration::from_secs(10)).await), Url::mock(&spawn_node("fast").await)]);

        assert_eq!(block_number(&service).await, "fast eth_blockNumber single");
        assert!(service.metrics.get_metrics().lines().any(|line| line.starts_with("dynode_failovers_total{") && line.contains("reason=\"slow\"")));
    }

    #[tokio::test]
    async fn test_slow_read_waits_for_the_active_node_when_the_next_one_errors() {
        let failing = serve(Router::new().fallback(|| async { json!({ "jsonrpc": "2.0", "error": { "code": -32000, "message": "block not found" }, "id": 1 }).to_string() })).await;
        let service = with_backup(vec![Url::mock(&spawn_slow_node("slow", Duration::from_millis(300)).await), Url::mock(&failing)]);

        assert_eq!(block_number(&service).await, "slow eth_blockNumber single");
    }

    #[tokio::test]
    async fn test_proxy_request_keeps_fields_of_successful_responses() {
        let chain_types: ChainTypesConfig = serde_json::from_value(json!({
            "bitcoin": { "fields": [{ "path": "/api/v2/address/**", "method": "GET", "params": {}, "keep": ["balance"] }] },
            "stellar": { "fields": [{ "path": "/accounts/**", "method": "GET", "keep": ["sequence", "balances"] }] },
            "ton": { "fields": [{ "path": "/api/v3/addressInformation", "method": "GET", "params": { "address": "*" }, "keep": ["balance"] }] },
            "tron": { "fields": [{ "path": "/wallet/getaccount", "method": "POST", "keep": ["balance", "address"] }] },
            "hypercore": { "fields": [{ "path": "/info", "method": "POST", "params": { "type": "spotMeta" }, "keep": ["tokens", "universe"] }] },
            "solana": { "fields": [{ "call": "getVoteAccounts", "keep": ["current"] }] }
        }))
        .unwrap();
        let address = || ProxyRequest::mock(Chain::Bitcoin, Method::GET, "/api/v2/address/bc1q", b"");
        let spot_meta = || ProxyRequest::mock(Chain::HyperCore, Method::POST, "/info", br#"{"type":"spotMeta"}"#);
        let horizon = r#"{"type":"https://stellar.org/horizon-errors/not_found","title":"Resource Missing","status":404,"detail":"The resource at the url requested was not found."}"#;
        let behind = r#"{"jsonrpc":"2.0","error":{"code":-32005,"message":"Node is behind by 120 slots"},"id":1}"#;
        let tron_error = r#"{"Error":"class org.tron.core.exception.BadItemException : address is invalid"}"#;
        let hypercore_error = r#"{"status":"err","response":"Unknown request"}"#;

        for (request, status, body, expected) in [
            (address(), 200, r#"{"address":"bc1q","balance":"5","txids":["ab"]}"#, r#"{"balance":"5"}"#),
            (
                ProxyRequest::mock_jsonrpc(Chain::Solana, "getVoteAccounts"),
                200,
                r#"{"jsonrpc":"2.0","result":{"current":[],"delinquent":[]},"id":1}"#,
                r#"{"id":1,"jsonrpc":"2.0","result":{"current":[]}}"#,
            ),
            (ProxyRequest::mock(Chain::Stellar, Method::GET, "/accounts/GABC", b""), 404, horizon, horizon),
            (address(), 400, r#"{"error":"Invalid address"}"#, r#"{"error":"Invalid address"}"#),
            (address(), 200, "<html>502 Bad Gateway</html>", "<html>502 Bad Gateway</html>"),
            (
                ProxyRequest::mock(Chain::Ton, Method::GET, "/api/v3/addressInformation?address=EQ", b""),
                200,
                r#"{"error":"Incorrect address"}"#,
                r#"{"error":"Incorrect address"}"#,
            ),
            (ProxyRequest::mock(Chain::Tron, Method::POST, "/wallet/getaccount", br#"{"address":"T","visible":true}"#), 200, tron_error, tron_error),
            (spot_meta(), 200, hypercore_error, hypercore_error),
            (spot_meta(), 422, "Failed to deserialize the JSON body into the target type", "Failed to deserialize the JSON body into the target type"),
            (ProxyRequest::mock_jsonrpc(Chain::Solana, "getVoteAccounts"), 200, behind, behind),
        ] {
            let node = serve(Router::new().fallback(move || async move { (StatusCode::from_u16(status).unwrap(), body) })).await;
            let service = NodeService {
                chain_types: chain_types.clone(),
                ..NodeService::mock(ChainConfig {
                    urls: vec![Url::mock(&node)],
                    ..ChainConfig::mock(request.chain)
                })
            };
            let response = service.proxy_request(&request).await.unwrap();

            assert_eq!((response.status, response.body), (status, Bytes::from_static(expected.as_bytes())));
        }
    }

    #[tokio::test]
    async fn test_proxy_request_forwards_chain_headers() {
        let node = serve(Router::new().fallback(|headers: HeaderMap| async move { headers.get("x-chain-header").and_then(|value| value.to_str().ok()).unwrap_or_default().to_string() })).await;
        let chain = |chain| {
            (
                chain,
                ChainConfig {
                    urls: vec![Url::mock(&node)],
                    ..ChainConfig::mock(chain)
                },
            )
        };
        let service = NodeService::new(
            HashMap::from([chain(Chain::Ton), chain(Chain::Ethereum)]),
            Metrics::mock(),
            gem_reqwest::reqwest_client(),
            serde_json::from_value(json!({ "ton": { "headers": { "forward": ["x-chain-header"] } } })).unwrap(),
            RequestCache::default(),
            RetryConfig::default(),
            HeadersConfig { forward: vec![CONTENT_TYPE.to_string()] },
            DynodeBroadcastWebhookClient::disabled(),
            MonitoringConfig { enabled: false, ..MonitoringConfig::mock() },
        );

        for (chain, expected) in [(Chain::Ton, "5"), (Chain::Ethereum, "")] {
            let mut request = ProxyRequest::mock(chain, Method::GET, "/api/v3/masterchainInfo", b"");
            request.headers.insert("x-chain-header", HeaderValue::from_static("5"));

            assert_eq!(service.proxy_request(&request).await.unwrap().body, expected);
        }
    }

    #[tokio::test]
    async fn test_failed_override_falls_back_to_nodes() {
        let node = spawn_node("node").await;
        let config = |fallback| ChainConfig {
            urls: vec![Url::mock(&node)],
            overrides: Some(vec![Override {
                call: Some("getTransaction".to_string()),
                path: None,
                url: "http://127.0.0.1:9".to_string(),
                headers: None,
                fallback,
                relay: false,
                request: Default::default(),
            }]),
            ..ChainConfig::mock(Chain::Solana)
        };
        let request = ProxyRequest::mock_jsonrpc(Chain::Solana, "getTransaction");

        for (fallback, retry_config, falls_back) in [(true, RetryConfig::mock(), true), (false, RetryConfig::mock(), false), (true, RetryConfig::default(), false)] {
            let service = NodeService {
                retry_config,
                ..NodeService::mock(config(fallback))
            };
            let result = service.proxy_request_to_node(&request, RPC_ROUTE, &mut None).await;
            assert_eq!(result.is_ok_and(|response| response.status == StatusCode::OK.as_u16()), falls_back);
        }
    }

    #[tokio::test]
    async fn test_batch_calls_follow_their_overrides() {
        let node = spawn_node("node").await;
        let helius = spawn_node("override").await;
        let closed = "http://127.0.0.1:9";
        let config = |node: &str, url: &str| ChainConfig {
            urls: vec![Url::mock(node)],
            overrides: Some(vec![Override {
                call: Some("getProgramAccounts".to_string()),
                path: None,
                url: url.to_string(),
                headers: None,
                fallback: false,
                relay: false,
                request: Default::default(),
            }]),
            ..ChainConfig::mock(Chain::Solana)
        };
        let failed = NodeServiceError::UpstreamsFailed.to_string();

        for (methods, node, override_url, status, expected) in [
            (
                vec!["getProgramAccounts", "getProgramAccounts"],
                node.as_str(),
                helius.as_str(),
                StatusCode::OK,
                ["1 override getProgramAccounts batch", "2 override getProgramAccounts batch"].map(String::from).to_vec(),
            ),
            (
                vec!["getProgramAccounts", "getSlot", "getProgramAccounts"],
                node.as_str(),
                helius.as_str(),
                StatusCode::OK,
                ["1 override getProgramAccounts batch", "2 node getSlot single", "3 override getProgramAccounts batch"].map(String::from).to_vec(),
            ),
            (vec!["getProgramAccounts", "getSlot"], node.as_str(), closed, StatusCode::OK, vec![format!("1 {failed}"), "2 node getSlot single".to_string()]),
            (vec!["getProgramAccounts", "getSlot"], closed, closed, StatusCode::INTERNAL_SERVER_ERROR, vec![format!("1 {failed}"), format!("2 {failed}")]),
        ] {
            let response = NodeService::mock(config(node, override_url)).proxy_request(&ProxyRequest::mock_batch(Chain::Solana, &methods)).await.unwrap();
            let results = serde_json::from_slice::<Vec<Value>>(&response.body).unwrap();
            let results = results
                .iter()
                .map(|result| format!("{} {}", result["id"], result["result"].as_str().or(result["error"]["message"].as_str()).unwrap()))
                .collect::<Vec<_>>();
            assert_eq!(response.status, status.as_u16());
            assert_eq!(results, expected);
        }
    }

    #[tokio::test]
    async fn test_rejected_requests_share_one_metric_label() {
        let service = NodeService::mock(ChainConfig {
            allowlist: Some(AllowlistConfig::mock()),
            ..ChainConfig::mock(Chain::Bitcoin)
        });
        for path in ["/random/a1", "/random/b2"] {
            let response = service.proxy_request(&ProxyRequest::mock(Chain::Bitcoin, Method::GET, path, &[])).await.unwrap();
            assert_eq!(response.status, NodeServiceError::RequestNotAllowed.status());
        }

        let encoded = service.metrics.get_metrics();
        assert!(encoded.contains(r#"path="rejected""#));
        assert!(!encoded.contains("/random"));
    }

    #[test]
    fn test_get_chain_config_found() {
        let service = NodeService::mock(ChainConfig::mock(Chain::Bitcoin));
        let request = ProxyRequest::mock(Chain::Bitcoin, Method::POST, "/", &[]);

        let result = service.get_chain_config(&request);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().chain, Chain::Bitcoin);
    }

    #[test]
    fn test_get_chain_config_not_found() {
        let service = NodeService::mock(ChainConfig::mock(Chain::Bitcoin));
        let request = ProxyRequest::mock(Chain::Ethereum, Method::POST, "/", &[]);

        let result = service.get_chain_config(&request);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Chain ethereum not configured"));
    }

    #[tokio::test]
    async fn test_proxy_request_denies_disallowed_jsonrpc_method() {
        let service = NodeService {
            chain_types: ChainTypesConfig::mock(),
            ..NodeService::mock(ChainConfig::mock(Chain::Ethereum))
        };
        let request = ProxyRequest::mock_jsonrpc(Chain::Ethereum, "unsupported_method");

        let response = service.proxy_request(&request).await.unwrap();

        assert_eq!(response.status, StatusCode::FORBIDDEN.as_u16());
        assert_eq!(
            serde_json::from_slice::<Value>(&response.body).unwrap(),
            serde_json::json!({
                "error": { "message": NodeServiceError::RequestNotAllowed.to_string() }
            })
        );
    }

    #[tokio::test]
    async fn test_proxy_request_denies_unconfigured_chain() {
        let service = NodeService::mock(ChainConfig::mock(Chain::Bitcoin));

        let response = service.proxy_request(&ProxyRequest::mock_jsonrpc(Chain::Ethereum, "eth_chainId")).await.unwrap();

        assert_eq!(response.status, StatusCode::FORBIDDEN.as_u16());
        assert_eq!(Refusal::Chain.to_string(), "chain is not allowed");
        assert!(service.metrics.get_metrics().contains(r#"path="rejected""#));
    }

    #[tokio::test]
    async fn test_proxy_request_allowed_jsonrpc_reaches_proxy_path() {
        let service = NodeService {
            chain_types: ChainTypesConfig::mock(),
            ..NodeService::mock(ChainConfig {
                urls: vec![Url::mock("http://127.0.0.1:9")],
                ..ChainConfig::mock(Chain::Ethereum)
            })
        };
        let request = ProxyRequest::mock_jsonrpc(Chain::Ethereum, "eth_chainId");

        let result = service.proxy_request(&request).await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_proxy_request_hides_upstream_url_on_retry_failure() {
        let service = NodeService {
            retry_config: RetryConfig::mock_with_errors(vec![ErrorMatcherConfig {
                status: Some(500),
                ..ErrorMatcherConfig::default()
            }]),
            ..NodeService::mock(ChainConfig {
                urls: vec![Url::mock("http://127.0.0.1:9/secret-key"), Url::mock("http://127.0.0.1:10/other-secret-key")],
                ..ChainConfig::mock(Chain::Solana)
            })
        };
        let request = ProxyRequest::mock_jsonrpc(Chain::Solana, "getSlot");

        let response = service.proxy_request(&request).await.unwrap();
        let body = serde_json::from_slice::<JsonRpcErrorResponse>(&response.body).unwrap();

        assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR.as_u16());
        assert_eq!(body.error.message, NodeServiceError::UpstreamsFailed.to_string());
    }
}
