use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gem_evm::method::ETH_CALL;
use primitives::ChainType;
use serde::Deserialize;
use serde_json::Value;
use serde_serializers::{duration, size};

use super::format::Formats;
use super::path::{path_matches, path_without_query};
use crate::cache::decoder::{ContractCall, ContractRequest, decode_contract_calls};
use crate::jsonrpc_types::JsonRpcCall;

const ANY_ADDRESS: &str = "*";

#[derive(Debug, Default, Clone, Deserialize)]
pub struct CacheConfig {
    pub memory: MemoryConfig,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct MemoryConfig {
    #[serde(deserialize_with = "size::deserialize")]
    pub max: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct CacheRules {
    pub(super) cache: Vec<CacheRule>,
    pub(super) contracts: ContractCacheConfig,
}

impl CacheRules {
    pub(crate) fn from_rules(cache: Vec<CacheRule>) -> Self {
        Self {
            cache,
            contracts: ContractCacheConfig::default(),
        }
    }

    pub(crate) fn path_ttl(&self, path: &str, method: &str, body: &[u8]) -> Option<Duration> {
        self.cache.iter().find(|rule| rule.matches_path_request(path, method, Some(body))).and_then(|rule| rule.ttl)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.cache.is_empty() && self.contracts.is_empty()
    }

    pub(crate) fn call_ttl(&self, chain_type: &ChainType, call: &JsonRpcCall) -> Option<Duration> {
        self.contracts.ttl(chain_type, ContractRequest::JsonRpc(call))
    }

    pub(crate) fn request_ttl(&self, chain_type: &ChainType, path: &str, method: &str, body: &[u8]) -> Option<Duration> {
        self.contracts
            .ttl(
                chain_type,
                ContractRequest::Http {
                    path: path_without_query(path),
                    method,
                    body,
                },
            )
            .or_else(|| self.path_ttl(path, method, body))
    }

    pub(crate) fn rpc_ttl(&self, method: &str) -> Option<Duration> {
        self.cache.iter().find(|rule| rule.matches_rpc(method)).and_then(|rule| rule.ttl)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct CacheRule {
    pub(crate) path: Option<String>,
    pub(crate) method: Option<String>,
    pub(crate) call: Option<String>,
    #[serde(default, deserialize_with = "duration::deserialize_option")]
    pub(crate) ttl: Option<Duration>,
    #[serde(default)]
    pub(crate) params: HashMap<String, Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct ContractCacheConfig {
    #[serde(default)]
    pub(super) methods: Vec<ContractMethodRule>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct ContractMethodRule {
    addresses: HashSet<String>,
    identifiers: Vec<String>,
    #[serde(deserialize_with = "duration::deserialize")]
    ttl: Duration,
}

impl CacheRule {
    pub(crate) fn matches_path_request(&self, path: &str, method: &str, body: Option<&[u8]>) -> bool {
        let Some(rule_method) = self.method.as_ref() else {
            return false;
        };
        if method != rule_method {
            return false;
        }

        let Some(rule_path) = self.path.as_ref() else {
            return false;
        };
        path_matches(rule_path, path_without_query(path), Formats::none()) && self.matches_body(body)
    }

    pub(crate) fn matches_rpc(&self, rpc_method: &str) -> bool {
        rpc_method != ETH_CALL && self.call.as_deref() == Some(rpc_method)
    }

    fn matches_body(&self, body: Option<&[u8]>) -> bool {
        if self.params.is_empty() {
            return true;
        }

        let Some(body_bytes) = body else {
            return false;
        };

        let Ok(value) = serde_json::from_slice::<Value>(body_bytes) else {
            return false;
        };

        let Some(object) = value.as_object() else {
            return false;
        };

        self.params.iter().all(|(key, expected)| object.get(key) == Some(expected))
    }
}

impl ContractCacheConfig {
    fn is_empty(&self) -> bool {
        self.methods.iter().all(|method| method.addresses.is_empty() || method.identifiers.is_empty())
    }

    fn ttl(&self, chain_type: &ChainType, request: ContractRequest<'_>) -> Option<Duration> {
        let calls = decode_contract_calls(chain_type, request)?;
        self.ttl_for_calls(chain_type, &calls)
    }

    fn ttl_for_calls(&self, chain_type: &ChainType, calls: &[ContractCall]) -> Option<Duration> {
        self.methods.iter().find_map(|method| method.matches(chain_type, calls).then_some(method.ttl))
    }
}

impl ContractMethodRule {
    fn matches(&self, chain_type: &ChainType, calls: &[ContractCall]) -> bool {
        !calls.is_empty()
            && !self.identifiers.is_empty()
            && calls.len().is_multiple_of(self.identifiers.len())
            && calls.chunks_exact(self.identifiers.len()).all(|chunk| {
                chunk.iter().zip(&self.identifiers).all(|(call, identifier)| {
                    self.addresses.iter().any(|address| address == ANY_ADDRESS || address.eq_ignore_ascii_case(&call.address))
                        && match chain_type {
                            ChainType::Ethereum => identifier.eq_ignore_ascii_case(&call.identifier),
                            _ => identifier == &call.identifier,
                        }
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use primitives::{Chain, DAY, MINUTE};

    use crate::config::ChainTypesConfig;

    use super::*;

    const CONTRACT: &str = "0x1111111111111111111111111111111111111111";

    #[test]
    fn test_ttl_default_none() {
        let rule: CacheRule = serde_json::from_value(serde_json::json!({
            "path": "/wallet/getaccount",
            "method": "POST"
        }))
        .unwrap();

        assert_eq!(rule.ttl, None);
    }

    #[test]
    fn test_ttl_duration_string() {
        let rule: CacheRule = serde_json::from_value(serde_json::json!({
            "path": "/api/data",
            "method": "GET",
            "ttl": "1m"
        }))
        .unwrap();

        assert_eq!(rule.ttl, Some(MINUTE));
    }

    #[test]
    fn test_contract_method_sequence_matching() {
        let rule = ContractMethodRule {
            addresses: HashSet::from(["0x25eb".to_string()]),
            identifiers: ["factory::new_pool_key", "factory::pool_simple_info", "factory::pool_id"].map(str::to_string).to_vec(),
            ttl: MINUTE,
        };
        let calls = ["factory::new_pool_key", "factory::pool_simple_info", "factory::pool_id"]
            .map(|identifier| ContractCall {
                address: "0x25eb".to_string(),
                identifier: identifier.to_string(),
            })
            .to_vec();

        assert!(rule.matches(&ChainType::Sui, &calls));
        assert!(rule.matches(&ChainType::Sui, &[calls.clone(), calls].concat()));
        assert!(!rule.matches(
            &ChainType::Sui,
            &[ContractCall {
                address: "0x25eb".to_string(),
                identifier: "pool::calculate_swap_result".to_string(),
            }]
        ));
    }

    #[test]
    fn test_path_rule_matches_everything_under_a_prefix() {
        let rule: CacheRule = serde_json::from_value(serde_json::json!({ "path": "/v2/assets/**", "method": "GET", "ttl": "1d" })).unwrap();

        assert!(rule.matches_path_request("/v2/assets/31566704", "GET", None));
        assert!(rule.matches_path_request("/v2/assets/31566704?include-all=true", "GET", None));
        assert!(!rule.matches_path_request("/v2/assets", "GET", None));
        assert!(!rule.matches_path_request("/v2/assets-other/1", "GET", None));
        assert!(!rule.matches_path_request("/v2/assets/31566704", "POST", None));
    }

    #[test]
    fn test_contract_rule_for_any_address() {
        let rule = ContractMethodRule {
            addresses: HashSet::from([ANY_ADDRESS.to_string()]),
            identifiers: vec!["0x313ce567".to_string()],
            ttl: MINUTE,
        };
        let call = |address: &str, identifier: &str| ContractCall {
            address: address.to_string(),
            identifier: identifier.to_string(),
        };

        assert!(rule.matches(&ChainType::Ethereum, &[call(CONTRACT, "0x313ce567")]));
        assert!(rule.matches(&ChainType::Ethereum, &[call("0x2222222222222222222222222222222222222222", "0x313CE567")]));
        assert!(!rule.matches(&ChainType::Ethereum, &[call(CONTRACT, "0x70a08231")]));
    }

    #[test]
    fn test_legacy_rpc_rule_compatibility() {
        let rule: CacheRule = serde_json::from_value(serde_json::json!({
            "call": "eth_chainId",
            "ttl": "1h"
        }))
        .unwrap();

        assert!(rule.matches_rpc("eth_chainId"));
        assert!(!rule.matches_rpc("eth_blockNumber"));

        let broad_evm_rule: CacheRule = serde_json::from_value(serde_json::json!({
            "call": "eth_call",
            "ttl": "1h"
        }))
        .unwrap();
        assert!(!broad_evm_rule.matches_rpc(ETH_CALL));
    }

    #[test]
    fn test_solana_program_rule_matches_program_accounts() {
        const PROGRAM: &str = "cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG";
        let config: ChainTypesConfig = serde_json::from_value(serde_json::json!({
            "solana": {
                "contracts": {
                    "methods": [{
                        "addresses": [PROGRAM],
                        "identifiers": ["getProgramAccounts"],
                        "ttl": "1d"
                    }]
                }
            }
        }))
        .unwrap();
        let rules = config.cache_rules(Chain::Solana).unwrap();
        let call = |program: &str| JsonRpcCall::mock_with_params(1, "getProgramAccounts", serde_json::json!([program, { "encoding": "base64" }]));

        assert_eq!(rules.call_ttl(&ChainType::Solana, &call(PROGRAM)), Some(DAY));
        assert_eq!(rules.call_ttl(&ChainType::Solana, &call("whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc")), None);
    }

    #[test]
    fn test_contract_call_config_resolves_by_chain_type() {
        let config: ChainTypesConfig = serde_json::from_value(serde_json::json!({
            "ethereum": {
                "contracts": {
                    "methods": [{
                        "identifiers": ["0x1698ee82"],
                        "ttl": "5m",
                        "addresses": [CONTRACT]
                    }]
                }
            }
        }))
        .unwrap();

        let ethereum = config.cache_rules(Chain::Ethereum).unwrap();
        assert_eq!(ethereum.contracts.methods.len(), 1);
        assert_eq!(ethereum.call_ttl(&ChainType::Ethereum, &JsonRpcCall::mock_eth_call(CONTRACT, "0x1698ee82")), Some(MINUTE * 5));
        assert_eq!(
            config.cache_rules(Chain::Optimism).unwrap().call_ttl(&ChainType::Ethereum, &JsonRpcCall::mock_eth_call(CONTRACT, "0x1698ee82")),
            Some(MINUTE * 5)
        );
        assert!(config.cache_rules(Chain::Solana).is_none());
    }
}
