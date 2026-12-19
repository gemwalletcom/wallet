use std::collections::HashMap;
use std::iter;

use primitives::{Chain, ChainType};
use serde::Deserialize;

use crate::jsonrpc_types::RequestType;

use super::cache::ContractCacheConfig;
use super::fields::FieldsRule;
use super::format::Formats;
use super::refusal::Refusal;
use super::{AllowlistConfig, CacheRule, CacheRules, ChainConfig, HeadersConfig, ResponseFields};

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(from = "HashMap<ChainType, ChainTypeConfig>")]
pub struct ChainTypesConfig {
    chain_types: HashMap<ChainType, ChainTypeConfig>,
}

impl From<HashMap<ChainType, ChainTypeConfig>> for ChainTypesConfig {
    fn from(mut chain_types: HashMap<ChainType, ChainTypeConfig>) -> Self {
        for config in chain_types.values_mut() {
            for policy in config.chains.values_mut() {
                policy.formats.inherit(&config.policy.formats);
            }
        }
        Self { chain_types }
    }
}

impl ChainTypesConfig {
    pub fn route(&self, chain_config: &ChainConfig, request_type: &RequestType) -> Result<String, Refusal> {
        let allowlists = self.allowlists(chain_config);
        if allowlists.iter().all(|allowlist| allowlist.is_empty()) {
            return Ok(request_type.route());
        }
        AllowlistConfig::route(&allowlists, request_type, self.formats(chain_config.chain))
    }

    fn policies(&self, chain: Chain) -> impl Iterator<Item = &ChainPolicyConfig> {
        self.chain_types.get(&chain.chain_type()).into_iter().flat_map(move |config| iter::once(&config.policy).chain(config.chains.get(&chain)))
    }

    fn formats(&self, chain: Chain) -> &Formats {
        self.policies(chain).last().map_or(Formats::none(), |policy| &policy.formats)
    }

    fn allowlists<'a>(&'a self, chain_config: &'a ChainConfig) -> Vec<&'a AllowlistConfig> {
        if let Some(allowlist) = chain_config.allowlist.as_ref() {
            return vec![allowlist];
        }
        self.policies(chain_config.chain).filter_map(|policy| policy.allowlist.as_ref()).collect()
    }

    pub(crate) fn cache_rules(&self, chain: Chain) -> Option<CacheRules> {
        let cache = self.policies(chain).flat_map(|policy| &policy.cache).cloned().collect();
        let contracts = ContractCacheConfig {
            methods: self.policies(chain).flat_map(|policy| &policy.contracts.methods).cloned().collect(),
        };
        let rules = CacheRules { cache, contracts };
        (!rules.is_empty()).then_some(rules)
    }

    pub(crate) fn response_fields(&self, chain: Chain, request_type: &RequestType) -> Option<ResponseFields<'_>> {
        let rules: Vec<&FieldsRule> = self.policies(chain).flat_map(|policy| &policy.fields).collect();
        ResponseFields::new(&rules, request_type, self.formats(chain))
    }

    pub(crate) fn headers(&self, chain: Chain, defaults: &HeadersConfig) -> HeadersConfig {
        HeadersConfig {
            forward: defaults
                .forward
                .iter()
                .chain(self.policies(chain).flat_map(|policy| policy.headers.iter().flat_map(|headers| &headers.forward)))
                .cloned()
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChainTypeConfig {
    #[serde(flatten)]
    policy: ChainPolicyConfig,
    #[serde(default)]
    chains: HashMap<Chain, ChainPolicyConfig>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChainPolicyConfig {
    allowlist: Option<AllowlistConfig>,
    #[serde(default)]
    formats: Formats,
    #[serde(default)]
    cache: Vec<CacheRule>,
    #[serde(default)]
    contracts: ContractCacheConfig,
    #[serde(default)]
    fields: Vec<FieldsRule>,
    headers: Option<HeadersConfig>,
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use std::time::Duration;

    use super::*;
    use crate::config::RPC_ROUTE;
    use primitives::Chain;
    use serde_json::json;

    #[test]
    fn test_chain_formats_extend_chain_type_formats() {
        let config: ChainTypesConfig = serde_json::from_value(json!({
            "bitcoin": {
                "formats": { "hash": { "chars": "hex", "length": 64 } },
                "allowlist": [
                    { "path": "/api/v2/tx/{hash}", "method": "GET" },
                    { "path": "/api/v2/utxo/{address}", "method": "GET" }
                ],
                "chains": {
                    "doge": { "formats": { "address": { "prefix": "D", "chars": "base58", "length": "26-35" } } }
                }
            }
        }))
        .unwrap();
        let request = |path: &str| RequestType::from_request("GET", path.to_string(), Bytes::new());
        let transaction = request("/api/v2/tx/98dd4d9a586620f84e8066f1b015d663f9c0c94c4e0e02377840c3e6d43e2ad3");
        let doge = ChainConfig::mock(Chain::Doge);

        assert_eq!(config.route(&doge, &transaction).as_deref(), Ok("/api/v2/tx/{hash}"));
        assert_eq!(config.route(&doge, &request("/api/v2/utxo/DH5yaieqoZN36fDVciNyRueRGvGLR3mr7L")).as_deref(), Ok("/api/v2/utxo/{address}"));
        assert_eq!(
            config.route(&doge, &request("/api/v2/tx/mvp-doge-4E84D2BC-2ADF-4AAA-8DDD-69B959EF9551")).unwrap_err().to_string(),
            "path is not /api/v2/tx/{hash}"
        );
        assert_eq!(
            config.route(&ChainConfig::mock(Chain::Litecoin), &request("/api/v2/utxo/DH5yaieqoZN36fDVciNyRueRGvGLR3mr7L")).unwrap_err().to_string(),
            "path is not /api/v2/utxo/{address}"
        );
        assert!(config.route(&ChainConfig::mock(Chain::Litecoin), &transaction).is_ok());
    }

    #[test]
    fn test_chain_headers_extend_forwarded_headers() {
        let config: ChainTypesConfig = serde_json::from_value(json!({
            "ton": { "headers": { "forward": ["x-actions-version"] } },
            "bitcoin": { "chains": { "doge": { "headers": { "forward": ["x-doge"] } } } }
        }))
        .unwrap();
        let defaults = HeadersConfig { forward: vec!["content-type".to_string()] };

        assert_eq!(config.headers(Chain::Ton, &defaults).forward, ["content-type", "x-actions-version"]);
        assert_eq!(config.headers(Chain::Doge, &defaults).forward, ["content-type", "x-doge"]);
        assert_eq!(config.headers(Chain::Bitcoin, &defaults).forward, ["content-type"]);
        assert_eq!(config.headers(Chain::Ethereum, &defaults).forward, ["content-type"]);
    }

    #[test]
    fn test_chain_types_reject_unknown_keys() {
        for config in [json!({ "ton": { "header": { "forward": ["x-actions-version"] } } }), json!({ "bitcoin": { "chains": { "doge": { "field": [] } } } })] {
            assert!(serde_json::from_value::<ChainTypesConfig>(config).unwrap_err().to_string().starts_with("unknown field"));
        }
    }

    #[test]
    fn test_cache_policies_extend_without_changing_access() {
        let config: ChainTypesConfig = serde_json::from_value(json!({
            "ethereum": {
                "allowlist": [{ "call": "eth_chainId" }],
                "cache": [{ "call": "eth_blockNumber", "ttl": "1m" }],
                "chains": {
                    "ethereum": {
                        "cache": [
                            { "call": "eth_blockNumber", "ttl": "2m" },
                            { "call": "eth_chainId", "ttl": "3m" }
                        ]
                    }
                }
            }
        }))
        .unwrap();
        let ethereum = config.cache_rules(Chain::Ethereum).unwrap();
        let optimism = config.cache_rules(Chain::Optimism).unwrap();
        assert_eq!(ethereum.rpc_ttl("eth_blockNumber"), Some(Duration::from_secs(60)));
        assert_eq!(ethereum.rpc_ttl("eth_chainId"), Some(Duration::from_secs(180)));
        assert_eq!(optimism.rpc_ttl("eth_blockNumber"), Some(Duration::from_secs(60)));
        assert_eq!(optimism.rpc_ttl("eth_chainId"), None);
        let chain = ChainConfig::mock(Chain::Ethereum);
        assert!(config.route(&chain, &RequestType::mock_jsonrpc("eth_chainId")).is_ok());
        assert!(config.route(&chain, &RequestType::mock_jsonrpc("eth_blockNumber")).is_err());
        assert!(config.cache_rules(Chain::Solana).is_none());
    }

    #[test]
    fn test_allows_chain_type_policy() {
        let config: ChainTypesConfig = serde_json::from_value(json!({
            "ethereum": {
                "allowlist": [
                    { "call": "eth_call" }
                ]
            }
        }))
        .unwrap();

        assert!(config.route(&ChainConfig::mock(Chain::Ethereum), &RequestType::mock_jsonrpc("eth_call")).is_ok());
        assert!(config.route(&ChainConfig::mock(Chain::Arbitrum), &RequestType::mock_jsonrpc("eth_call")).is_ok());
        assert!(config.route(&ChainConfig::mock(Chain::Ethereum), &RequestType::mock_jsonrpc("unsupported_method")).is_err());
    }

    #[test]
    fn test_unconfigured_and_empty_allowlist_are_unrestricted() {
        let config: ChainTypesConfig = serde_json::from_value(json!({
            "solana": {}
        }))
        .unwrap();

        let block = RequestType::from_request("GET", "/v1/blocks/by_height/1215808983?with_transactions=true".to_string(), Bytes::new());

        assert_eq!(config.route(&ChainConfig::mock(Chain::Tron), &RequestType::mock_jsonrpc("unknown_method")).as_deref(), Ok(RPC_ROUTE));
        assert_eq!(config.route(&ChainConfig::mock(Chain::Solana), &RequestType::mock_jsonrpc("unknown_method")).as_deref(), Ok(RPC_ROUTE));
        assert_eq!(config.route(&ChainConfig::mock(Chain::Aptos), &block).as_deref(), Ok("/v1/blocks/by_height/1215808983?with_transactions=true"));
    }

    #[test]
    fn test_chain_allowlist_extends_chain_type_allowlist() {
        let config: ChainTypesConfig = serde_json::from_value(json!({
            "cosmos": {
                "allowlist": [
                    { "path": "/cosmos/bank/v1beta1/balances/**", "method": "GET" }
                ],
                "chains": {
                    "thorchain": {
                        "allowlist": [
                            { "path": "/thorchain/quote/swap", "method": "GET" }
                        ]
                    }
                }
            }
        }))
        .unwrap();
        let balance = RequestType::from_request("GET", "/cosmos/bank/v1beta1/balances/thor15r90lnu7wa4ll0ex6rqu77ysavfjkehazqse5u".to_string(), Bytes::new());
        let quote = RequestType::from_request("GET", "/thorchain/quote/swap?from_asset=SOL.SOL".to_string(), Bytes::new());
        let denied = RequestType::from_request("GET", "/thorchain/vaults/asgard".to_string(), Bytes::new());

        let chain = ChainConfig::mock(Chain::Thorchain);
        assert_eq!(config.route(&chain, &balance).as_deref(), Ok("/cosmos/bank/v1beta1/balances/**"));
        assert_eq!(config.route(&chain, &quote).as_deref(), Ok("/thorchain/quote/swap"));
        assert_eq!(config.route(&chain, &denied), Err(Refusal::Path));
    }
}
