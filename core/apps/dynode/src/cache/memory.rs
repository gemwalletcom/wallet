use std::collections::{BTreeSet, HashMap};
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, Instant};

use primitives::Chain;

use super::types::CacheEntry;
use crate::config::routes::RouteConfig;
use crate::config::{CacheConfig, CacheRules, ChainConfig, ChainTypesConfig};
use crate::jsonrpc_types::{JsonRpcCall, RequestType};
use crate::proxy::ProxyResponse;

#[derive(Debug, PartialEq, Eq, Hash)]
enum CacheScope {
    Chain(Chain),
    Provider { group: String, service: String },
}

impl CacheScope {
    fn provider(group: &str, service: &str) -> Self {
        Self::Provider {
            group: group.to_string(),
            service: service.to_string(),
        }
    }
}

#[derive(Debug, Default)]
struct CacheStore {
    entries: HashMap<String, CacheEntry>,
    oldest: BTreeSet<(Instant, String)>,
    expiring: BTreeSet<(Instant, String)>,
    size: usize,
}

impl CacheStore {
    fn insert(&mut self, key: String, entry: CacheEntry, max_size: usize) {
        self.remove(&key);
        self.size += entry.size();
        self.oldest.insert((entry.created_at, key.clone()));
        if let Some(expires_at) = entry.expires_at {
            self.expiring.insert((expires_at, key.clone()));
        }
        self.entries.insert(key, entry);

        let now = Instant::now();
        while self.expiring.first().is_some_and(|(expires_at, _)| *expires_at < now) {
            if let Some((_, key)) = self.expiring.pop_first() {
                self.remove(&key);
            }
        }
        while self.size > max_size {
            let Some((_, key)) = self.oldest.pop_first() else {
                break;
            };
            self.remove(&key);
        }
    }

    fn remove(&mut self, key: &str) {
        if let Some(entry) = self.entries.remove(key) {
            self.size -= entry.size();
            self.oldest.remove(&(entry.created_at, key.to_string()));
            if let Some(expires_at) = entry.expires_at {
                self.expiring.remove(&(expires_at, key.to_string()));
            }
        }
    }
}

#[derive(Debug)]
struct NamespaceCache {
    store: RwLock<CacheStore>,
    rules: CacheRules,
}

impl NamespaceCache {
    fn new(rules: CacheRules) -> Self {
        Self {
            store: RwLock::new(CacheStore::default()),
            rules,
        }
    }
}

#[derive(Debug, Default)]
pub struct RequestCache {
    namespaces: HashMap<CacheScope, NamespaceCache>,
    max_memory: usize,
}

impl RequestCache {
    pub(crate) fn for_chains<'a>(config: &CacheConfig, chain_types: &ChainTypesConfig, chains: impl IntoIterator<Item = &'a ChainConfig>) -> Self {
        let rules = chains.into_iter().filter_map(|chain| chain_types.cache_rules(chain.chain).map(|rules| (CacheScope::Chain(chain.chain), rules)));
        Self::new(config.memory.max, rules)
    }

    pub(crate) fn for_routes(config: &CacheConfig, routes: &HashMap<String, RouteConfig>) -> Self {
        let rules = routes
            .iter()
            .filter(|(_, route)| !route.cache.is_empty())
            .filter_map(|(service, route)| Some((CacheScope::provider(route.groups.first()?, service), CacheRules::from_rules(route.cache.clone()))));
        Self::new(config.memory.max, rules)
    }

    fn new(max_memory: usize, rules: impl IntoIterator<Item = (CacheScope, CacheRules)>) -> Self {
        Self {
            namespaces: rules.into_iter().map(|(scope, rules)| (scope, NamespaceCache::new(rules))).collect(),
            max_memory,
        }
    }

    pub(crate) fn provider_ttl(&self, group: &str, service: &str, path: &str, method: &str, body: &[u8]) -> Option<Duration> {
        self.namespaces.get(&CacheScope::provider(group, service))?.rules.path_ttl(path, method, body)
    }

    pub(crate) fn get_provider(&self, group: &str, service: &str, key: &str) -> Option<ProxyResponse> {
        self.get_scoped(&CacheScope::provider(group, service), key)
    }

    pub(crate) fn set_provider(&self, group: &str, service: &str, key: String, response: ProxyResponse, ttl: Duration) {
        self.set_scoped(&CacheScope::provider(group, service), key, response, ttl);
    }

    fn get_scoped(&self, scope: &CacheScope, key: &str) -> Option<ProxyResponse> {
        let cache = self.namespaces.get(scope)?;
        let read_guard = cache.store.read().unwrap_or_else(PoisonError::into_inner);
        let entry = read_guard.entries.get(key)?;
        if entry.is_expired() {
            drop(read_guard);
            let mut write_guard = cache.store.write().unwrap_or_else(PoisonError::into_inner);
            if write_guard.entries.get(key).is_some_and(CacheEntry::is_expired) {
                write_guard.remove(key);
            }
            return None;
        }
        Some(entry.response.clone().into_cached())
    }

    fn set_scoped(&self, scope: &CacheScope, key: String, response: ProxyResponse, ttl: Duration) {
        if let Some(cache) = self.namespaces.get(scope) {
            let entry = CacheEntry::new(response, ttl);
            let mut guard = cache.store.write().unwrap_or_else(PoisonError::into_inner);
            guard.insert(key, entry, self.max_memory / self.namespaces.len());
        }
    }

    pub(crate) fn get(&self, chain: &Chain, key: &str) -> Option<ProxyResponse> {
        self.get_scoped(&CacheScope::Chain(*chain), key)
    }

    pub(crate) fn set(&self, chain: &Chain, key: String, response: ProxyResponse, ttl: Duration) {
        self.set_scoped(&CacheScope::Chain(*chain), key, response, ttl);
    }

    pub(crate) fn should_cache_request(&self, chain: &Chain, request_type: &RequestType) -> Option<Duration> {
        let RequestType::Regular { path, method, body } = request_type else {
            return None;
        };
        self.namespaces.get(&CacheScope::Chain(*chain))?.rules.request_ttl(&chain.chain_type(), path, method, body)
    }

    pub(crate) fn should_cache_call(&self, chain: &Chain, call: &JsonRpcCall) -> Option<Duration> {
        let rules = &self.namespaces.get(&CacheScope::Chain(*chain))?.rules;
        rules.call_ttl(&chain.chain_type(), call).or_else(|| rules.rpc_ttl(&call.method))
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;

    use primitives::{HOUR, MINUTE};
    use reqwest::StatusCode;
    use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue};

    use super::*;
    use crate::config::MemoryConfig;
    use crate::proxy::CacheStatus;
    use crate::proxy::constants::JSON_CONTENT_TYPE;

    #[test]
    fn test_set_and_get_cache() {
        let cache = RequestCache::mock();
        let chain = Chain::Ethereum;

        let response = ProxyResponse::with_content_type(StatusCode::OK.as_u16(), Bytes::from_static(b"test"), JSON_CONTENT_TYPE);
        cache.set(&chain, "test_key".to_string(), response.clone(), MINUTE);

        let cached = cache.get(&chain, "test_key").unwrap();
        assert_eq!(cached, response.clone().into_cached());
        for (request_id, latency, expected_latency) in [("first", 5, "5ms"), ("second", 10, "10ms")] {
            let annotated = cache.get(&chain, "test_key").unwrap().with_proxy_headers(request_id, Duration::from_millis(latency), CacheStatus::Hit);
            assert_eq!(
                annotated.headers,
                HeaderMap::from_iter([
                    (CONTENT_TYPE, HeaderValue::from_static(JSON_CONTENT_TYPE)),
                    ("x-request-id".parse().unwrap(), HeaderValue::from_static(request_id)),
                    ("x-upstream-latency".parse().unwrap(), HeaderValue::from_static(expected_latency)),
                    ("x-cache".parse().unwrap(), HeaderValue::from_static("HIT")),
                ])
            );
        }
        assert_eq!(cache.get(&chain, "test_key"), Some(response.into_cached()));
    }

    #[test]
    fn test_should_cache_path_rule() {
        let cache = RequestCache::mock();
        let chain = Chain::Ethereum;

        let ttl = cache.should_cache_request(&chain, &RequestType::mock_regular("/api/v1/data", "GET", &[]));
        assert_eq!(ttl, Some(MINUTE * 5));

        let ttl = cache.should_cache_request(&chain, &RequestType::mock_regular("/api/v1/data", "POST", &[]));
        assert_eq!(ttl, None);
    }

    #[test]
    fn test_should_cache_with_params() {
        let config: ChainTypesConfig = serde_json::from_value(serde_json::json!({
                "ethereum": {
                    "cache": [
                        {
                            "path": "/info",
                            "method": "POST",
                            "ttl": "200s",
                            "params": {
                                "type": "metaAndAssetCtxs"
                            }
                        }
                    ]
                }
        }))
        .unwrap();
        let cache = RequestCache::for_chains(&CacheConfig::mock(), &config, [ChainConfig::mock(Chain::Ethereum)].iter());
        let chain = Chain::Ethereum;

        let ttl = cache.should_cache_request(&chain, &RequestType::mock_regular("/info", "POST", br#"{"type":"metaAndAssetCtxs"}"#));
        assert_eq!(ttl, Some(Duration::from_secs(200)));

        let ttl = cache.should_cache_request(&chain, &RequestType::mock_regular("/info", "POST", br#"{"type":"other"}"#));
        assert_eq!(ttl, None);

        let ttl = cache.should_cache_request(&chain, &RequestType::mock_regular("/info", "POST", &[]));
        assert_eq!(ttl, None);
    }

    #[test]
    fn test_should_cache_call() {
        let cache = RequestCache::mock();
        let chain = Chain::Ethereum;

        let call = JsonRpcCall::mock(1, "eth_blockNumber");

        let ttl = cache.should_cache_call(&chain, &call);
        assert_eq!(ttl, Some(MINUTE));
    }

    #[test]
    fn test_should_cache_with_function_params() {
        let config: ChainTypesConfig = serde_json::from_value(serde_json::json!({
                "aptos": {
                    "cache": [
                        {
                            "path": "/v1/view",
                            "method": "POST",
                            "ttl": "1h",
                            "params": {
                                "function": "0x1::delegation_pool::operator_commission_percentage"
                            }
                        }
                    ]
                }
        }))
        .unwrap();
        let cache = RequestCache::for_chains(&CacheConfig::mock(), &config, [ChainConfig::mock(Chain::Aptos)].iter());
        let chain = Chain::Aptos;

        let body1 = r#"{
            "function": "0x1::delegation_pool::operator_commission_percentage",
            "type_arguments": [],
            "arguments": ["0xdb5247f859ce63dbe8940cf8773be722a60dcc594a8be9aca4b76abceb251b8e"]
        }"#
        .as_bytes()
        .to_vec();

        let ttl = cache.should_cache_request(&chain, &RequestType::mock_regular("/v1/view", "POST", &body1));
        assert_eq!(ttl, Some(HOUR));

        let body2 = r#"{
            "function": "0x1::delegation_pool::operator_commission_percentage",
            "type_arguments": [],
            "arguments": ["0xabcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890"]
        }"#
        .as_bytes()
        .to_vec();

        let ttl = cache.should_cache_request(&chain, &RequestType::mock_regular("/v1/view", "POST", &body2));
        assert_eq!(ttl, Some(HOUR));

        let body3 = r#"{
            "function": "0x1::other_module::other_function",
            "type_arguments": [],
            "arguments": ["0xdb5247f859ce63dbe8940cf8773be722a60dcc594a8be9aca4b76abceb251b8e"]
        }"#
        .as_bytes()
        .to_vec();

        let ttl = cache.should_cache_request(&chain, &RequestType::mock_regular("/v1/view", "POST", &body3));
        assert_eq!(ttl, None);
    }

    #[test]
    fn test_cache_namespaces_and_provider_headers() {
        let nodes = RequestCache::mock();
        let cache = RequestCache::mock_providers(&CacheConfig::mock());
        let node = ProxyResponse::with_content_type(200, Bytes::from_static(b"node"), JSON_CONTENT_TYPE);
        let mut headers = HeaderMap::from_iter([(CONTENT_TYPE, HeaderValue::from_static("application/json"))]);
        headers.append("x-provider", HeaderValue::from_static("first"));
        headers.append("x-provider", HeaderValue::from_static("second"));
        let provider = ProxyResponse::new(200, headers.clone(), Bytes::from_static(b"provider"));
        nodes.set(&Chain::Ethereum, "same".into(), node.clone(), MINUTE);
        cache.set_provider("evm", "ethereum", "same".into(), provider.clone(), MINUTE);
        cache.set_provider("evm", "disabled", "same".into(), provider.clone(), MINUTE);

        assert_eq!(nodes.get(&Chain::Ethereum, "same"), Some(node.into_cached()));
        let cached = cache.get_provider("evm", "ethereum", "same").unwrap();
        assert_eq!((cached.status, &cached.headers, &cached.body[..], cached.is_from_cache()), (200, &headers, b"provider".as_slice(), true));
        assert_eq!(cache.get_provider("other", "ethereum", "same"), None);
        assert_eq!(cache.get_provider("evm", "disabled", "same"), None);
        let mut isolated = cache.get_provider("evm", "ethereum", "same").unwrap();
        isolated.headers.clear();
        isolated.body.clear();
        assert_eq!(cache.get_provider("evm", "ethereum", "same"), Some(provider.into_cached()));
    }

    #[test]
    fn test_provider_cache_requires_explicit_matching_rules() {
        let cache = RequestCache::mock_providers(&CacheConfig::mock());
        for (service, path, method, body, ttl) in [
            ("ethereum", "/info?key=one", "POST", br#"{"type":"meta"}"#.as_slice(), Some(MINUTE)),
            ("ethereum", "/info", "GET", br#"{"type":"meta"}"#.as_slice(), None),
            ("ethereum", "/info", "POST", br#"{"type":"other"}"#.as_slice(), None),
            ("ethereum", "/other", "POST", br#"{"type":"meta"}"#.as_slice(), None),
            ("disabled", "/info", "POST", br#"{"type":"meta"}"#.as_slice(), None),
        ] {
            assert_eq!(cache.provider_ttl("evm", service, path, method, body), ttl);
        }
    }

    #[test]
    fn test_chain_and_provider_caches_have_independent_budgets() {
        let response = ProxyResponse::with_content_type(200, Bytes::from_static(b"response"), JSON_CONTENT_TYPE);
        let size = CacheEntry::new(response.clone(), MINUTE).size();
        let node_config = CacheConfig { memory: MemoryConfig { max: 2 * size } };
        let provider_config = CacheConfig { memory: MemoryConfig { max: 3 * size } };
        let chains = [ChainConfig::mock(Chain::Ethereum), ChainConfig::mock(Chain::Optimism)];
        let nodes = RequestCache::for_chains(&node_config, &ChainTypesConfig::mock(), chains.iter());
        let providers = RequestCache::mock_providers(&provider_config);
        nodes.set(&Chain::Ethereum, "first".into(), response.clone(), MINUTE);
        nodes.set(&Chain::Ethereum, "second".into(), response.clone(), MINUTE);
        nodes.set(&Chain::Optimism, "other".into(), response.clone(), MINUTE);
        for key in ["first", "second", "third"] {
            providers.set_provider("evm", "ethereum", key.into(), response.clone(), MINUTE);
        }

        assert_eq!(nodes.get(&Chain::Ethereum, "first"), None);
        assert_eq!(nodes.get(&Chain::Ethereum, "second"), Some(response.clone().into_cached()));
        assert_eq!(nodes.get(&Chain::Optimism, "other"), Some(response.clone().into_cached()));
        for key in ["first", "second", "third"] {
            assert_eq!(providers.get_provider("evm", "ethereum", key), Some(response.clone().into_cached()));
        }
        assert_eq!(nodes.get_provider("evm", "ethereum", "first"), None);
        assert_eq!(providers.get(&Chain::Ethereum, "second"), None);
        for (cache, expected_size) in [(&nodes, node_config.memory.max), (&providers, provider_config.memory.max)] {
            let mut total = 0;
            for namespace in cache.namespaces.values() {
                total += namespace.store.read().unwrap().entries.values().map(CacheEntry::size).sum::<usize>();
            }
            assert_eq!(total, expected_size);
        }
    }

    #[test]
    fn test_full_cache_keeps_the_newest_entries_and_counts_each_once() {
        let response = ProxyResponse::with_content_type(200, Bytes::from_static(b"response"), JSON_CONTENT_TYPE);
        let size = CacheEntry::new(response.clone(), MINUTE).size();
        let config = CacheConfig { memory: MemoryConfig { max: 3 * size } };
        let cache = RequestCache::for_chains(&config, &ChainTypesConfig::mock(), [ChainConfig::mock(Chain::Ethereum)].iter());
        let stored = || {
            let store = cache.namespaces.get(&CacheScope::Chain(Chain::Ethereum)).unwrap().store.read().unwrap();
            let mut keys = store.entries.keys().cloned().collect::<Vec<_>>();
            keys.sort();
            (keys, store.oldest.len(), store.expiring.len(), store.size)
        };

        for key in ["a", "a", "b", "c"] {
            cache.set(&Chain::Ethereum, key.into(), response.clone(), MINUTE);
        }
        assert_eq!(stored(), (vec!["a".to_string(), "b".to_string(), "c".to_string()], 3, 3, 3 * size));

        cache.set(&Chain::Ethereum, "a".into(), response.clone(), MINUTE);
        for index in 0..100 {
            cache.set(&Chain::Ethereum, format!("key{index:03}"), response.clone(), MINUTE);
        }
        assert_eq!(stored(), (vec!["key097".to_string(), "key098".to_string(), "key099".to_string()], 3, 3, 3 * size));
    }

    #[test]
    fn test_full_cache_drops_an_expired_entry_before_an_older_one() {
        let response = ProxyResponse::with_content_type(200, Bytes::from_static(b"response"), JSON_CONTENT_TYPE);
        let config = CacheConfig {
            memory: MemoryConfig {
                max: 2 * CacheEntry::new(response.clone(), MINUTE).size(),
            },
        };
        let cache = RequestCache::for_chains(&config, &ChainTypesConfig::mock(), [ChainConfig::mock(Chain::Ethereum)].iter());

        cache.set(&Chain::Ethereum, "older".into(), response.clone(), MINUTE);
        cache.set(&Chain::Ethereum, "expired".into(), response.clone(), Duration::from_nanos(1));
        cache.set(&Chain::Ethereum, "newer".into(), response.clone(), MINUTE);

        let store = cache.namespaces.get(&CacheScope::Chain(Chain::Ethereum)).unwrap().store.read().unwrap();
        let mut keys = store.entries.keys().cloned().collect::<Vec<_>>();
        keys.sort();
        assert_eq!(keys, vec!["newer".to_string(), "older".to_string()]);
    }

    #[test]
    fn test_expired_entries_are_removed_in_both_caches() {
        let nodes = RequestCache::mock();
        let providers = RequestCache::mock_providers(&CacheConfig::mock());
        let response = ProxyResponse::with_content_type(200, Bytes::from_static(b"expired"), JSON_CONTENT_TYPE);
        nodes.set(&Chain::Ethereum, "expired".into(), response.clone(), Duration::from_nanos(1));
        providers.set_provider("evm", "ethereum", "expired".into(), response, Duration::from_nanos(1));
        assert_eq!(nodes.get(&Chain::Ethereum, "expired"), None);
        assert_eq!(providers.get_provider("evm", "ethereum", "expired"), None);
        for cache in [&nodes, &providers] {
            for namespace in cache.namespaces.values() {
                let store = namespace.store.read().unwrap();
                assert_eq!((store.entries.len(), store.oldest.len(), store.expiring.len(), store.size), (0, 0, 0, 0));
            }
        }
    }

    #[test]
    fn test_chain_cache_extends_chain_type_cache() {
        const CONTRACT: &str = "0x1111111111111111111111111111111111111111";
        const SELECTOR: &str = "0x1698ee82";

        let config: ChainTypesConfig = serde_json::from_value(serde_json::json!({
                "ethereum": {
                    "cache": [
                        { "rpc_method": "eth_blockNumber", "ttl": "1m" }
                    ],
                    "contracts": {
                        "methods": [{
                            "addresses": [CONTRACT],
                            "identifiers": [SELECTOR],
                            "ttl": "30s"
                        }]
                    }
                }
        }))
        .unwrap();
        let cache = RequestCache::for_chains(&CacheConfig::mock(), &config, [ChainConfig::mock(Chain::Ethereum)].iter());

        assert_eq!(cache.should_cache_call(&Chain::Ethereum, &JsonRpcCall::mock(1, "eth_blockNumber")), Some(Duration::from_secs(60)));
        assert_eq!(cache.should_cache_call(&Chain::Ethereum, &JsonRpcCall::mock_eth_call(CONTRACT, SELECTOR)), Some(Duration::from_secs(30)));
    }
}
