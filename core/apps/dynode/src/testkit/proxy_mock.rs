use bytes::Bytes;
use std::collections::HashMap;
use std::sync::Arc;

use chain_providers::BroadcastProviders;
use primitives::Chain;
use reqwest::Method;
use reqwest::header::HeaderMap;

use crate::cache::RequestCache;
use crate::config::{HeadersConfig, RetryConfig};
use crate::jsonrpc_types::JsonRpcCall;
use crate::metrics::Metrics;
use crate::proxy::{ProxyRequest, ProxyRequestService};
use crate::webhook::DynodeBroadcastWebhookClient;

impl ProxyRequest {
    pub fn mock(chain: Chain, method: Method, path: &str, body: &[u8]) -> Self {
        Self::new(
            method,
            HeaderMap::new(),
            Bytes::copy_from_slice(body),
            path.to_string(),
            path.to_string(),
            "example.com".to_string(),
            "test-agent".to_string(),
            chain,
        )
    }

    pub fn mock_jsonrpc(chain: Chain, method: &str) -> Self {
        Self::mock(chain, Method::POST, "/", format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":[],"id":1}}"#).as_bytes())
    }

    pub fn mock_batch(chain: Chain, methods: &[&str]) -> Self {
        let calls = methods.iter().zip(1..).map(|(method, id)| JsonRpcCall::mock(id, method)).collect::<Vec<_>>();
        Self::mock(chain, Method::POST, "/", &serde_json::to_vec(&calls).unwrap())
    }
}

impl ProxyRequestService {
    pub fn mock(headers_config: HeadersConfig) -> Self {
        Self::new(
            Metrics::mock(),
            RequestCache::default(),
            gem_reqwest::reqwest_client(),
            HashMap::from([(Chain::Ethereum, headers_config)]),
            DynodeBroadcastWebhookClient::disabled(),
            Arc::new(BroadcastProviders::from_chains([Chain::Ethereum])),
            RetryConfig::default(),
        )
    }
}
