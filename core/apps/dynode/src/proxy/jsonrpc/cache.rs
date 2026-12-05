use std::time::Duration;

use bytes::Bytes;
use gem_tracing::{DurationMs, info_with_fields};
use reqwest::StatusCode;
use serde_json::Value;

use crate::BoxError;
use crate::cache::RequestCache;
use crate::jsonrpc_types::{JsonRpcCall, JsonRpcResponse, JsonRpcResult};
use crate::proxy::ProxyResponse;
use crate::proxy::constants::JSON_CONTENT_TYPE;
use crate::proxy::proxy_request::ProxyRequest;

const HEX_PREFIX: &str = "0x";

pub(super) fn get(call: &JsonRpcCall, request: &ProxyRequest, cache: &RequestCache) -> Option<JsonRpcResult> {
    cache.get(&request.chain, &call.cache_key(&request.host, &request.path_with_query)).and_then(|response| result(call, &response))
}

pub(super) fn get_many(calls: &[JsonRpcCall], ttls: &[Option<Duration>], request: &ProxyRequest, cache: &RequestCache) -> Vec<Option<JsonRpcResult>> {
    let mut results = Vec::with_capacity(calls.len());
    for (call, ttl) in calls.iter().zip(ttls) {
        results.push(if ttl.is_some() { get(call, request, cache) } else { None });
    }
    results
}

pub(super) fn set_result(call: &JsonRpcCall, result: &Value, ttl: Duration, request: &ProxyRequest, cache: &RequestCache) -> Result<(), BoxError> {
    if is_empty_answer(result) {
        return Ok(());
    }
    let result = Bytes::from(serde_json::to_vec(result)?);
    let size = result.len();
    let cached = ProxyResponse::with_content_type(StatusCode::OK.as_u16(), result, JSON_CONTENT_TYPE);
    cache.set(&request.chain, call.cache_key(&request.host, &request.path_with_query), cached, ttl);

    info_with_fields!(
        "Cache SET",
        id = request.id.as_str(),
        chain = request.chain.as_ref(),
        host = request.host.as_str(),
        method = call.method.as_str(),
        ttl_ms = ttl.as_millis(),
        size_bytes = size,
        duration = DurationMs(request.elapsed()),
    );
    Ok(())
}

pub(super) fn set_many(calls: &[JsonRpcCall], ttls: &[Option<Duration>], responses: &[Value], request: &ProxyRequest, cache: &RequestCache) -> Result<(), BoxError> {
    if calls.len() != ttls.len() || calls.len() != responses.len() {
        return Ok(());
    }
    if calls.iter().zip(responses).any(|(call, response)| response.get("id").and_then(Value::as_u64) != Some(call.id)) {
        return Ok(());
    }

    for ((call, ttl), response) in calls.iter().zip(ttls).zip(responses) {
        if let (Some(ttl), Some(result)) = (ttl, response.get("result")) {
            set_result(call, result, *ttl, request, cache)?;
        }
    }
    Ok(())
}

fn is_empty_answer(result: &Value) -> bool {
    match result {
        Value::Null => true,
        Value::String(value) => value.strip_prefix(HEX_PREFIX).is_some_and(|digits| digits.bytes().all(|digit| digit == b'0')),
        Value::Array(values) => values.is_empty(),
        _ => false,
    }
}

fn result(call: &JsonRpcCall, cached: &ProxyResponse) -> Option<JsonRpcResult> {
    Some(JsonRpcResult::Success(JsonRpcResponse {
        jsonrpc: call.jsonrpc.clone(),
        result: serde_json::from_slice(&cached.body).ok()?,
        id: Some(call.id),
    }))
}

#[cfg(test)]
mod tests {
    use primitives::{Chain, MINUTE};
    use reqwest::Method;
    use reqwest::header::{CONTENT_TYPE, HOST, HeaderMap, HeaderValue};
    use serde_json::json;

    use super::*;
    use crate::config::{CacheConfig, ChainConfig, ChainTypesConfig};

    #[test]
    fn test_result_cache_roundtrip_rebuilds_request_id() {
        let policies: ChainTypesConfig = serde_json::from_value(json!({
            "ethereum": { "cache": [{ "rpc_method": "eth_chainId", "ttl": "1m" }] }
        }))
        .unwrap();
        let cache = RequestCache::for_chains(&CacheConfig::mock(), &policies, [ChainConfig::mock(Chain::Ethereum)].iter());
        let request = ProxyRequest::from_http(Method::POST, HeaderMap::from_iter([(HOST, HeaderValue::from_static("example.com"))]), Bytes::new(), "/ethereum", Chain::Ethereum).unwrap();
        let call = JsonRpcCall::mock(1, "eth_chainId");
        set_result(&call, &json!("0x1"), MINUTE, &request, &cache).unwrap();
        let stored = cache.get(&Chain::Ethereum, &call.cache_key(&request.host, &request.path_with_query)).unwrap();
        assert_eq!(stored.body, br#""0x1""#.to_vec());
        assert_eq!(stored.headers, HeaderMap::from_iter([(CONTENT_TYPE, HeaderValue::from_static(JSON_CONTENT_TYPE))]));
        for id in [1, 42] {
            assert_eq!(
                serde_json::to_value(get(&JsonRpcCall::mock(id, "eth_chainId"), &request, &cache).unwrap()).unwrap(),
                json!({ "jsonrpc": "2.0", "result": "0x1", "id": id })
            );
        }
    }

    #[test]
    fn test_empty_answers_are_not_cached() {
        let policies: ChainTypesConfig = serde_json::from_value(json!({
            "ethereum": { "cache": [{ "rpc_method": "eth_getCode", "ttl": "30d" }] }
        }))
        .unwrap();
        let cache = RequestCache::for_chains(&CacheConfig::mock(), &policies, [ChainConfig::mock(Chain::Ethereum)].iter());
        let request = ProxyRequest::from_http(Method::POST, HeaderMap::from_iter([(HOST, HeaderValue::from_static("example.com"))]), Bytes::new(), "/ethereum", Chain::Ethereum).unwrap();

        for (id, answer, cached) in [
            (1, json!("0x6080"), true),
            (2, json!("0x"), false),
            (3, Value::Null, false),
            (4, json!([]), false),
            (5, json!(format!("0x{:064}", 0)), false),
            (6, json!(format!("0x{:064}", 1)), true),
            (7, json!([{ "pubkey": "pool" }]), true),
        ] {
            let call = JsonRpcCall::mock_with_params(id, "eth_getCode", json!([format!("0x{id:040}"), "latest"]));
            set_result(&call, &answer, MINUTE, &request, &cache).unwrap();
            assert_eq!(get(&call, &request, &cache).is_some(), cached, "{answer}");
        }
    }

    #[test]
    fn test_cached_result_uses_request_id_and_rejects_invalid_json() {
        let call = JsonRpcCall::mock(42, "eth_chainId");
        let cached = ProxyResponse::with_content_type(200, Bytes::from_static(br#""0x1""#), JSON_CONTENT_TYPE);
        let invalid = ProxyResponse::with_content_type(200, Bytes::from_static(b"invalid"), JSON_CONTENT_TYPE);

        assert_eq!(serde_json::to_value(result(&call, &cached).unwrap()).unwrap(), json!({ "jsonrpc": "2.0", "result": "0x1", "id": 42 }));
        assert!(result(&call, &invalid).is_none());
    }
}
