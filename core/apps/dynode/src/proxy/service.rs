use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::Arc;
use std::time::Instant;

use bytes::Bytes;
use chain_providers::BroadcastProviders;
use gem_tracing::{DurationMs, info_with_fields, log_with_fields};
use primitives::{Chain, ValueAccess};
use reqwest::Client;
use reqwest::StatusCode;
use reqwest::header::{CONTENT_LENGTH, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;

use crate::BoxError;
use crate::cache::CacheStatus;
use crate::cache::RequestCache;
use crate::config::{HeadersConfig, RetryConfig};
use crate::jsonrpc_types::RequestType;
use crate::metrics::Metrics;
use crate::proxy::constants::JSON_CONTENT_TYPE;
use crate::proxy::proxy_request::ProxyRequest;
use crate::proxy::request_url::{BroadcastUpstream, RequestUrl};
use crate::proxy::transport;
use crate::proxy::{ProxyResponse, response_log};
use crate::webhook::DynodeBroadcastWebhookClient;

const GRPC_ACCEPT_ENCODING: HeaderName = HeaderName::from_static("grpc-accept-encoding");
const GRPC_CONTENT_TYPE: &str = "application/grpc";

pub struct ProxyRequestService {
    pub(super) metrics: Metrics,
    pub(super) cache: RequestCache,
    client: Client,
    forward_headers: HashSet<HeaderName>,
    chain_headers: HashMap<Chain, HashSet<HeaderName>>,
    pub(super) broadcast_webhook: DynodeBroadcastWebhookClient,
    pub(super) broadcast_providers: Arc<BroadcastProviders>,
    pub(super) retry_config: RetryConfig,
}

impl ProxyRequestService {
    pub fn new(
        metrics: Metrics,
        cache: RequestCache,
        client: Client,
        headers: HeadersConfig,
        chain_headers: HashMap<Chain, HeadersConfig>,
        broadcast_webhook: DynodeBroadcastWebhookClient,
        broadcast_providers: Arc<BroadcastProviders>,
        retry_config: RetryConfig,
    ) -> Self {
        let names = |headers: &HeadersConfig| headers.forward.iter().filter_map(|name| HeaderName::from_str(name).ok()).filter(|name| *name != CONTENT_LENGTH).collect();

        Self {
            metrics,
            cache,
            client,
            forward_headers: names(&headers),
            chain_headers: chain_headers.iter().map(|(chain, headers)| (*chain, names(headers))).collect(),
            broadcast_webhook,
            broadcast_providers,
            retry_config,
        }
    }

    fn filter_headers(&self, chain: Chain, headers: &HeaderMap) -> HeaderMap {
        transport::filter_headers(headers, self.chain_headers.get(&chain).unwrap_or(&self.forward_headers))
    }

    fn build_headers(&self, chain: Chain, original: &HeaderMap) -> HeaderMap {
        let mut headers = self.filter_headers(chain, original);

        if original.get(CONTENT_TYPE).and_then(|value| value.to_str().ok()).is_some_and(|value| value.starts_with(GRPC_CONTENT_TYPE)) {
            headers.insert(GRPC_ACCEPT_ENCODING, HeaderValue::from_static("identity"));
        }

        headers
    }

    pub async fn forward_request(&self, request: &ProxyRequest, url: &RequestUrl, route: &str, broadcast_upstream: &mut Option<BroadcastUpstream>) -> Result<ProxyResponse, BoxError> {
        let started = Instant::now();
        let chain = request.chain;
        let request_type = request.request_type();

        if request.is_broadcast(&self.broadcast_providers) {
            *broadcast_upstream = url.broadcast_upstream();
        }
        let headers = self.build_headers(chain, &request.headers);

        let methods_for_metrics = match request_type {
            RequestType::JsonRpc(rpc_request) => rpc_request.get_methods_for_metrics(),
            RequestType::Regular { .. } => vec![route.to_string()],
        };
        self.metrics.add_proxy_request(request.chain.as_ref(), &methods_for_metrics);

        if let RequestType::JsonRpc(rpc_request) = request_type {
            return self.forward_jsonrpc(rpc_request, request, url, &headers, started).await;
        }

        let cache_ttl = self.cache.should_cache_request(&chain, request_type);
        let cache_key = cache_ttl.and_then(|_| request_type.cache_key(&request.host));
        if let Some(key) = &cache_key
            && let Some(response) = self.try_cache_hit(key, request, &methods_for_metrics)
        {
            return Ok(response);
        }

        let response = self.send_upstream(request, url, request.body.clone(), headers, route, started).await?;
        let status = response.status;
        let response_headers = response.headers;
        let body = response.body;

        let response_latency = request.elapsed();
        let headers = self.filter_headers(chain, &response_headers);

        let remote_host = url.url.host_str().unwrap_or_default();
        for method in &methods_for_metrics {
            self.metrics.add_proxy_upstream_response(request.chain.as_ref(), method, remote_host, status, started.elapsed().as_millis());
        }

        self.broadcast_webhook.notify_broadcast(request, url, status, &body, &self.broadcast_providers);

        let rpc_method = request_type.rpc_method(route);
        log_with_fields!(
            response_log(status),
            "Proxy response",
            id = request.id.as_str(),
            chain = request.chain.as_ref(),
            remote_host = remote_host,
            method = request.method.as_str(),
            uri = request.path_with_query.as_str(),
            rpc_method = rpc_method.as_str(),
            status = status,
            duration = DurationMs(started.elapsed()),
        );

        if let (Some(ttl), Some(key)) = (cache_ttl, cache_key)
            && cacheable_response(chain, &request.path, status, &body)
        {
            let content_type = response_headers.get(CONTENT_TYPE).and_then(|value| value.to_str().ok()).unwrap_or(JSON_CONTENT_TYPE);
            let cached = ProxyResponse::with_content_type(status, body.clone(), content_type);
            let size = cached.body.len();
            self.cache.set(&chain, key, cached, ttl);
            info_with_fields!(
                "Cache SET",
                id = request.id.as_str(),
                chain = chain.as_ref(),
                host = request.host.as_str(),
                method = request.method.as_str(),
                path = request.path.as_str(),
                ttl_ms = ttl.as_millis(),
                size_bytes = size,
                duration = DurationMs(request.elapsed()),
            );
        }

        Ok(ProxyResponse::new(status, headers, body).with_proxy_headers(request.id.as_str(), response_latency, CacheStatus::Miss))
    }

    pub(super) async fn send_upstream(&self, request: &ProxyRequest, url: &RequestUrl, body: Bytes, headers: HeaderMap, route: &str, started: Instant) -> Result<ProxyResponse, BoxError> {
        let upstream_request = url.build_request(&request.method, body, headers);
        let result = transport::send(&self.client, upstream_request).await;
        self.metrics.record_node_upstream(
            request.chain,
            url.url.host_str().unwrap_or_default(),
            route,
            &request.request_type().rpc_method(route),
            result.as_ref().map_or(StatusCode::BAD_GATEWAY.as_u16(), |response| response.status),
            started.elapsed(),
        );
        Ok(result?)
    }

    fn try_cache_hit(&self, cache_key: &str, request: &ProxyRequest, methods_for_metrics: &[String]) -> Option<ProxyResponse> {
        if let Some(cached) = self.cache.get(&request.chain, cache_key) {
            for method_name in methods_for_metrics {
                self.metrics.add_cache_hit(request.chain.as_ref(), method_name);
            }

            info_with_fields!("Cache HIT", id = request.id.as_str(), chain = request.chain.as_ref(), host = &request.host, method = &methods_for_metrics.join(","));

            Some(cached.with_proxy_headers(request.id.as_str(), request.elapsed(), CacheStatus::Hit))
        } else {
            for method_name in methods_for_metrics {
                self.metrics.add_cache_miss(request.chain.as_ref(), method_name);
            }
            None
        }
    }
}

fn cacheable_response(chain: Chain, path: &str, status: u16, body: &[u8]) -> bool {
    if status != StatusCode::OK.as_u16() || body.is_empty() {
        return false;
    }
    if chain == Chain::Ton && path == "/api/v2/runGetMethod" {
        return serde_json::from_slice::<Value>(body).is_ok_and(|response| response.get("ok") == Some(&Value::Bool(true)) && response.get_value("result").and_then(|result| result.get_i64("exit_code")) == Ok(0));
    }
    if chain == Chain::Ton && path == "/api/v3/runGetMethod" {
        return serde_json::from_slice::<Value>(body).is_ok_and(|response| response.get_i64("exit_code") == Ok(0));
    }
    true
}

#[cfg(test)]
mod tests {
    use primitives::Chain;
    use reqwest::header;

    use super::*;
    use crate::config::HeadersConfig;
    use crate::proxy::constants::JSON_CONTENT_TYPE;

    #[test]
    fn test_cacheable_ton_get_method_requires_success() {
        for (status, body, expected) in [
            (200, r#"{"exit_code":0,"stack":[{"type":"cell","value":"result"}]}"#, true),
            (200, r#"{"exit_code":-13,"stack":[]}"#, false),
            (200, r#"{"exit_code":"0","stack":[]}"#, false),
            (200, r#"{"error":"upstream error"}"#, false),
            (200, "invalid JSON", false),
            (200, "", false),
            (429, r#"{"exit_code":0,"stack":[]}"#, false),
        ] {
            assert_eq!(cacheable_response(Chain::Ton, "/api/v3/runGetMethod", status, body.as_bytes()), expected);
        }
        assert!(cacheable_response(Chain::Tron, "/wallet/getchainparameters", 200, b"{}"));
    }

    #[test]
    fn test_cacheable_ton_v2_get_method_requires_success() {
        for (body, expected) in [
            (r#"{"ok":true,"result":{"exit_code":0,"stack":[]}}"#, true),
            (r#"{"ok":true,"result":{"exit_code":-13,"stack":[]}}"#, false),
            (r#"{"ok":false,"result":{"exit_code":0,"stack":[]}}"#, false),
            (r#"{"ok":false,"error":"upstream error"}"#, false),
            (r#"{"exit_code":0,"stack":[]}"#, false),
        ] {
            assert_eq!(cacheable_response(Chain::Ton, "/api/v2/runGetMethod", 200, body.as_bytes()), expected);
        }
    }

    #[test]
    fn test_build_headers_forwards_configured_headers() {
        let service = ProxyRequestService::mock(HeadersConfig {
            forward: vec![header::CONTENT_TYPE.to_string(), header::USER_AGENT.to_string()],
        });

        let mut original = HeaderMap::new();
        original.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(JSON_CONTENT_TYPE));
        original.insert(header::USER_AGENT, header::HeaderValue::from_static("TestAgent/1.0"));
        original.insert("x-drop", header::HeaderValue::from_static("dropped"));

        let headers = service.build_headers(Chain::Ethereum, &original);

        assert_eq!(headers.get(header::CONTENT_TYPE).unwrap(), JSON_CONTENT_TYPE);
        assert_eq!(headers.get(header::USER_AGENT).unwrap(), "TestAgent/1.0");
        assert!(headers.get("x-drop").is_none());
    }

    #[test]
    fn test_build_headers_drops_unconfigured_headers() {
        let service = ProxyRequestService::mock(HeadersConfig {
            forward: vec![header::CONTENT_TYPE.to_string(), header::CONTENT_LENGTH.to_string()],
        });

        let mut original = HeaderMap::new();
        original.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(JSON_CONTENT_TYPE));
        original.insert(header::CONTENT_LENGTH, header::HeaderValue::from_static("120"));
        original.insert(header::USER_AGENT, header::HeaderValue::from_static("TestAgent/1.0"));

        let headers = service.build_headers(Chain::Ethereum, &original);

        assert_eq!(headers.get(header::CONTENT_TYPE).unwrap(), JSON_CONTENT_TYPE);
        assert!(headers.get(header::CONTENT_LENGTH).is_none());
        assert!(headers.get(header::USER_AGENT).is_none());
    }

    #[test]
    fn test_build_headers_forces_grpc_identity_encoding() {
        let service = ProxyRequestService::mock(HeadersConfig {
            forward: vec![header::CONTENT_TYPE.to_string(), GRPC_ACCEPT_ENCODING.to_string()],
        });

        let mut original = HeaderMap::new();
        original.insert(header::CONTENT_TYPE, header::HeaderValue::from_static("application/grpc+proto"));
        original.insert(GRPC_ACCEPT_ENCODING, header::HeaderValue::from_static("gzip"));

        let headers = service.build_headers(Chain::Ethereum, &original);

        assert_eq!(headers.get(GRPC_ACCEPT_ENCODING).unwrap(), "identity");
    }
}
