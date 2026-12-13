use serde::Deserialize;

use super::format::Formats;
use super::params::ParamsPattern;
use super::path::{PathRule, split_query};
use crate::jsonrpc_types::{JsonRpcCall, JsonRpcRequest, RequestType};

pub const RPC_ROUTE: &str = "rpc";
pub const REJECTED_ROUTE: &str = "rejected";

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(transparent)]
pub struct AllowlistConfig(Vec<AllowlistRule>);

impl AllowlistConfig {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn route(&self, request_type: &RequestType, formats: &Formats) -> Option<String> {
        match request_type {
            RequestType::Regular { path, method, body } => self.0.iter().find_map(|rule| rule.path_route(path, method, body, formats)),
            RequestType::JsonRpc(JsonRpcRequest::Single(call)) => self.0.iter().any(|rule| rule.matches_rpc(call, formats)).then(|| RPC_ROUTE.to_string()),
            RequestType::JsonRpc(JsonRpcRequest::Batch(calls)) => calls.iter().all(|call| self.0.iter().any(|rule| rule.matches_rpc(call, formats))).then(|| RPC_ROUTE.to_string()),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum AllowlistRule {
    Rpc {
        call: String,
        #[serde(default)]
        params: Option<ParamsPattern>,
    },
    Path(PathRule),
}

impl AllowlistRule {
    fn path_route(&self, path: &str, method: &str, body: &[u8], formats: &Formats) -> Option<String> {
        match self {
            Self::Path(rule) => {
                let (path, query) = split_query(path);
                rule.matches(method, path, query, body, formats).then(|| rule.path.clone())
            }
            Self::Rpc { .. } => None,
        }
    }

    fn matches_rpc(&self, rpc_call: &JsonRpcCall, formats: &Formats) -> bool {
        match self {
            Self::Rpc { call, params } => *call == rpc_call.method && params.as_ref().is_none_or(|params| params.matches(&rpc_call.params, formats)),
            Self::Path(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use config::{Config, File, FileFormat};
    use serde_json::json;

    use super::*;

    #[test]
    fn test_allows_jsonrpc_single_method() {
        let config = AllowlistConfig::mock();

        assert_eq!(config.route(&RequestType::mock_jsonrpc("eth_call"), Formats::none()).as_deref(), Some(RPC_ROUTE));
        assert!(config.route(&RequestType::mock_jsonrpc("unsupported_method"), Formats::none()).is_none());
    }

    #[test]
    fn test_allows_jsonrpc_batch_only_when_all_methods_allowed() {
        let config = AllowlistConfig::mock();
        let allowed = RequestType::from_request(
            "POST",
            "/".to_string(),
            Bytes::from(
                serde_json::to_vec(&json!([
                    {"jsonrpc": "2.0", "method": "eth_call", "params": [], "id": 1},
                    {"jsonrpc": "2.0", "method": "eth_chainId", "params": [], "id": 2}
                ]))
                .unwrap(),
            ),
        );
        let denied = RequestType::from_request(
            "POST",
            "/".to_string(),
            Bytes::from(
                serde_json::to_vec(&json!([
                    {"jsonrpc": "2.0", "method": "eth_call", "params": [], "id": 1},
                    {"jsonrpc": "2.0", "method": "unsupported_method", "params": [], "id": 2}
                ]))
                .unwrap(),
            ),
        );

        assert!(config.route(&allowed, Formats::none()).is_some());
        assert!(config.route(&denied, Formats::none()).is_none());
    }

    #[test]
    fn test_allows_http_path_wildcard_without_query() {
        let config = AllowlistConfig::mock();
        let request = RequestType::from_request("GET", "/api/v2/address/bc1qtest?pageSize=25&details=txs".to_string(), Bytes::new());

        assert!(config.route(&request, Formats::none()).is_some());
    }

    #[test]
    fn test_rpc_params_limit_calls() {
        let config = Config::builder()
            .add_source(File::from_str("allowlist:\n  - call: ledger\n    params:\n      - ledger_index: validated\n", FileFormat::Yaml))
            .build()
            .unwrap()
            .get::<AllowlistConfig>("allowlist")
            .unwrap();
        let request = |params: serde_json::Value| RequestType::from_request("POST", "/".to_string(), Bytes::from(json!({"jsonrpc": "2.0", "method": "ledger", "params": params, "id": 1}).to_string()));

        assert_eq!(config.route(&request(json!([{"ledger_index": "validated"}])), Formats::none()).as_deref(), Some(RPC_ROUTE));
        assert!(config.route(&request(json!([{"ledger_index": 100, "transactions": true, "expand": true}])), Formats::none()).is_none());
    }

    #[test]
    fn test_path_params_check_query_and_body() {
        let config = Config::builder()
            .add_source(File::from_str("allowlist:\n  - path: /wallet/getblock\n    method: GET\n    params: {}\n", FileFormat::Yaml))
            .build()
            .unwrap()
            .get::<AllowlistConfig>("allowlist")
            .unwrap();
        let request = |path: &str, body: &'static [u8]| RequestType::from_request("GET", path.to_string(), Bytes::from_static(body));

        assert_eq!(config.route(&request("/wallet/getblock", b""), Formats::none()).as_deref(), Some("/wallet/getblock"));
        assert!(config.route(&request("/wallet/getblock?id_or_num=88367013&detail=true", b""), Formats::none()).is_none());
        assert!(config.route(&request("/wallet/getblock", br#"{"detail":true}"#), Formats::none()).is_none());
    }

    #[test]
    fn test_denies_unlisted_bitcoin_block_path() {
        let config = AllowlistConfig::mock();
        let request = RequestType::from_request("GET", "/api/v2/block/900000".to_string(), Bytes::new());

        assert!(config.route(&request, Formats::none()).is_none());
    }

    #[test]
    fn test_denies_http_path_method_mismatch() {
        let config = AllowlistConfig::mock();
        let request = RequestType::from_request("GET", "/api/v2/sendtx/".to_string(), Bytes::new());

        assert!(config.route(&request, Formats::none()).is_none());
    }

    #[test]
    fn test_empty_rules_match_nothing() {
        let config: AllowlistConfig = serde_json::from_value(json!([])).unwrap();

        assert!(config.route(&RequestType::mock_jsonrpc("unknown_method"), Formats::none()).is_none());
        assert!(config.route(&RequestType::from_request("GET", "/v1/blocks/by_height/1".to_string(), Bytes::new()), Formats::none()).is_none());
    }

    #[test]
    fn test_deserializes_mixed_rules_from_yaml() {
        #[derive(Deserialize)]
        struct Wrapper {
            allowlist: AllowlistConfig,
        }

        let input = "allowlist:\n  - call: eth_call\n  - path: /api/v2/address/**\n    method: GET\n";
        let wrapper = Config::builder().add_source(File::from_str(input, FileFormat::Yaml)).build().unwrap().try_deserialize::<Wrapper>().unwrap();

        assert!(wrapper.allowlist.route(&RequestType::mock_jsonrpc("eth_call"), Formats::none()).is_some());
        assert!(wrapper.allowlist.route(&RequestType::mock_jsonrpc("eth_chainId"), Formats::none()).is_none());
        assert!(wrapper.allowlist.route(&RequestType::from_request("GET", "/api/v2/address/bc1q".to_string(), Bytes::new()), Formats::none()).is_some());
        assert!(wrapper.allowlist.route(&RequestType::from_request("GET", "/api/v2/block/1".to_string(), Bytes::new()), Formats::none()).is_none());
    }
}
