use serde::Deserialize;

use super::format::Formats;
use super::params::{ParamsPattern, check_required, sends_field};
use super::path::{PathRule, split_query};
use super::refusal::{At, Refusal};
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

    pub fn route(allowlists: &[&Self], request_type: &RequestType, formats: &Formats) -> Result<String, Refusal> {
        let rules = || allowlists.iter().flat_map(|allowlist| allowlist.0.iter());
        match request_type {
            RequestType::Regular { path, method, body } => Refusal::closest(rules().filter_map(|rule| rule.path_route(path, method, body, formats)), || Refusal::Path),
            RequestType::JsonRpc(JsonRpcRequest::Single(call)) => Self::check_call(rules(), call, formats).map(|()| RPC_ROUTE.to_string()),
            RequestType::JsonRpc(JsonRpcRequest::Batch(calls)) => calls.iter().try_for_each(|call| Self::check_call(rules(), call, formats)).map(|()| RPC_ROUTE.to_string()),
        }
    }

    fn check_call<'a>(rules: impl Iterator<Item = &'a AllowlistRule>, call: &JsonRpcCall, formats: &Formats) -> Result<(), Refusal> {
        Refusal::closest(rules.filter_map(|rule| rule.check_rpc(call, formats)), || Refusal::Method(call.method.clone()))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub(super) enum AllowlistRule {
    Rpc {
        call: String,
        #[serde(default)]
        params: Option<ParamsPattern>,
        #[serde(default)]
        required: Vec<String>,
    },
    Path(PathRule),
}

impl AllowlistRule {
    pub(super) fn path_route(&self, path: &str, method: &str, body: &[u8], formats: &Formats) -> Option<Result<String, Refusal>> {
        match self {
            Self::Path(rule) => {
                let (path, query) = split_query(path);
                Some(rule.check(method, path, query, body, formats).map(|()| rule.path.clone()))
            }
            Self::Rpc { .. } => None,
        }
    }

    pub(super) fn check_rpc(&self, rpc_call: &JsonRpcCall, formats: &Formats) -> Option<Result<(), Refusal>> {
        match self {
            Self::Rpc { call, params, required } if *call == rpc_call.method => Some(
                params
                    .as_ref()
                    .map_or(Ok(()), |params| params.check(&rpc_call.params, formats))
                    .and_then(|()| check_required(required, At::Index(&At::Root("params"), 0), |name| sends_field(rpc_call.params.get(0), name)))
                    .map_err(|mismatch| Refusal::Params(rpc_call.method.clone(), mismatch)),
            ),
            Self::Rpc { .. } | Self::Path(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use config::{Config, File, FileFormat};
    use serde_json::json;

    use super::*;

    fn route(config: &AllowlistConfig, request: &RequestType) -> Result<String, Refusal> {
        AllowlistConfig::route(&[config], request, Formats::none())
    }

    #[test]
    fn test_allows_jsonrpc_single_method() {
        let config = AllowlistConfig::mock();

        assert_eq!(route(&config, &RequestType::mock_jsonrpc("eth_call")).as_deref(), Ok(RPC_ROUTE));
        assert_eq!(route(&config, &RequestType::mock_jsonrpc("unsupported_method")).unwrap_err().to_string(), "unsupported_method is not allowed");
    }

    #[test]
    fn test_refuses_jsonrpc_outside_the_root_path() {
        let body = Bytes::from_static(br#"{"jsonrpc":"2.0","method":"eth_call","params":[],"id":1}"#);
        let request = |path: &str| RequestType::from_request("POST", path.to_string(), body.clone());

        assert_eq!(route(&AllowlistConfig::mock(), &request("/")).as_deref(), Ok(RPC_ROUTE));
        assert_eq!(route(&AllowlistConfig::mock(), &request("/admin")), Err(Refusal::Path));
        assert_eq!(route(&AllowlistConfig::mock(), &request("/?key=value")), Err(Refusal::Path));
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

        assert!(route(&config, &allowed).is_ok());
        assert_eq!(route(&config, &denied).unwrap_err().to_string(), "unsupported_method is not allowed");
    }

    #[test]
    fn test_allows_http_path_wildcard_without_query() {
        let config = AllowlistConfig::mock();
        let request = RequestType::from_request("GET", "/api/v2/address/bc1qtest?pageSize=25&details=txs".to_string(), Bytes::new());

        assert!(route(&config, &request).is_ok());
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

        assert_eq!(route(&config, &request(json!([{"ledger_index": "validated"}]))).as_deref(), Ok(RPC_ROUTE));
        assert_eq!(
            route(&config, &request(json!([{"ledger_index": 100, "transactions": true, "expand": true}]))).unwrap_err().to_string(),
            "ledger params[0].ledger_index is not validated"
        );
    }

    #[test]
    fn test_rpc_required_fields_must_be_sent() {
        let config: AllowlistConfig = serde_json::from_value(json!([{
            "call": "eth_getLogs",
            "params": [{ "address": "0xpool", "topics": ["0xrefund"], "fromBlock": "*", "toBlock": "*" }],
            "required": ["address", "topics"]
        }]))
        .unwrap();
        let refusal = |params: serde_json::Value| {
            let body = json!({"jsonrpc": "2.0", "method": "eth_getLogs", "params": params, "id": 1}).to_string();
            route(&config, &RequestType::from_request("POST", "/".to_string(), Bytes::from(body))).err().map(|refusal| refusal.to_string())
        };

        assert_eq!(refusal(json!([{"address": "0xpool", "topics": ["0xrefund"], "fromBlock": "0x1"}])), None);
        assert_eq!(refusal(json!([{"address": "0xother", "topics": ["0xrefund"]}])).as_deref(), Some("eth_getLogs params[0].address is not 0xpool"));
        for params in [json!(null), json!([]), json!([{}]), json!([{"topics": ["0xrefund"]}]), json!({"address": "0xpool", "topics": ["0xrefund"]})] {
            assert!(refusal(params.clone()).is_some(), "{params} would search every contract");
        }
        assert_eq!(refusal(json!([{"address": "0xpool", "topics": []}])).as_deref(), Some("eth_getLogs params[0].topics must have one value"));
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

        assert_eq!(route(&config, &request("/wallet/getblock", b"")).as_deref(), Ok("/wallet/getblock"));
        assert_eq!(route(&config, &request("/wallet/getblock?id_or_num=88367013&detail=true", b"")).unwrap_err().to_string(), "query.id_or_num is not allowed");
        assert_eq!(route(&config, &request("/wallet/getblock", br#"{"detail":true}"#)).unwrap_err().to_string(), "body.detail is not allowed");
    }

    #[test]
    fn test_denies_unlisted_bitcoin_block_path() {
        let config = AllowlistConfig::mock();
        let request = RequestType::from_request("GET", "/api/v2/block/900000".to_string(), Bytes::new());

        assert_eq!(route(&config, &request), Err(Refusal::Path));
    }

    #[test]
    fn test_denies_http_path_method_mismatch() {
        let config = AllowlistConfig::mock();
        let request = RequestType::from_request("GET", "/api/v2/sendtx/".to_string(), Bytes::new());

        assert_eq!(route(&config, &request).unwrap_err().to_string(), "GET is not allowed on this path");
    }

    #[test]
    fn test_empty_rules_match_nothing() {
        let config: AllowlistConfig = serde_json::from_value(json!([])).unwrap();

        assert_eq!(route(&config, &RequestType::mock_jsonrpc("unknown_method")).unwrap_err().to_string(), "unknown_method is not allowed");
        assert_eq!(route(&config, &RequestType::from_request("GET", "/v1/blocks/by_height/1".to_string(), Bytes::new())), Err(Refusal::Path));
    }

    #[test]
    fn test_deserializes_mixed_rules_from_yaml() {
        #[derive(Deserialize)]
        struct Wrapper {
            allowlist: AllowlistConfig,
        }

        let input = "allowlist:\n  - call: eth_call\n  - path: /api/v2/address/**\n    method: GET\n";
        let wrapper = Config::builder().add_source(File::from_str(input, FileFormat::Yaml)).build().unwrap().try_deserialize::<Wrapper>().unwrap();

        assert!(route(&wrapper.allowlist, &RequestType::mock_jsonrpc("eth_call")).is_ok());
        assert!(route(&wrapper.allowlist, &RequestType::mock_jsonrpc("eth_chainId")).is_err());
        assert!(route(&wrapper.allowlist, &RequestType::from_request("GET", "/api/v2/address/bc1q".to_string(), Bytes::new())).is_ok());
        assert!(route(&wrapper.allowlist, &RequestType::from_request("GET", "/api/v2/block/1".to_string(), Bytes::new())).is_err());
    }
}
