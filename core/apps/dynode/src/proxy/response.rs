use std::time::Duration;

use super::constants::{GRPC_STATUS, JSON_CONTENT_TYPE, JSON_HEADER};
use crate::cache::CacheStatus;
use crate::config::{ErrorBody, ResponseFields};
use bytes::Bytes;
use gem_tracing::{error_fields_impl, info_with_fields_impl, warn_fields_impl};
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;

const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const X_UPSTREAM_LATENCY: HeaderName = HeaderName::from_static("x-upstream-latency");
const X_CACHE: HeaderName = HeaderName::from_static("x-cache");
const CACHE_ENTRY_OVERHEAD: usize = 64;

pub(crate) fn response_log(status: u16) -> fn(&str, &[(&str, &dyn std::fmt::Display)]) {
    match status {
        500.. => error_fields_impl,
        400.. => warn_fields_impl,
        _ => info_with_fields_impl,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProxyResponse {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Bytes,
    cache_status: CacheStatus,
}

impl ProxyResponse {
    pub fn new(status: u16, headers: HeaderMap, body: Bytes) -> Self {
        Self {
            status,
            headers,
            body,
            cache_status: CacheStatus::Miss,
        }
    }

    pub(crate) fn with_content_type(status: u16, body: Bytes, content_type: &str) -> Self {
        let content_type = if content_type == JSON_CONTENT_TYPE { JSON_HEADER } else { HeaderValue::from_str(content_type).unwrap_or(JSON_HEADER) };
        Self::new(status, HeaderMap::from_iter([(CONTENT_TYPE, content_type)]), body)
    }

    pub(crate) fn with_proxy_headers(mut self, request_id: &str, latency: Duration, cache_status: CacheStatus) -> Self {
        self.headers.insert(X_REQUEST_ID, HeaderValue::from_str(request_id).unwrap_or_else(|_| HeaderValue::from_static("unknown")));
        self.headers.insert(X_CACHE, HeaderValue::from_static(cache_status.into()));
        self.headers
            .insert(X_UPSTREAM_LATENCY, HeaderValue::from_str(&format!("{}ms", latency.as_millis())).unwrap_or_else(|_| HeaderValue::from_static("0ms")));
        self.cache_status = cache_status;
        self
    }

    pub(crate) fn into_cached(self) -> Self {
        Self { cache_status: CacheStatus::Hit, ..self }
    }

    pub(crate) fn is_success(&self) -> bool {
        let body = serde_json::from_slice::<Value>(&self.body).unwrap_or_default();
        (200..300).contains(&self.status) && self.headers.get(GRPC_STATUS).is_none_or(|status| status == "0") && ErrorBody::calls(&body).all(|error| error.message.is_none())
    }

    pub(crate) fn keep_fields(self, fields: &ResponseFields) -> Self {
        match self.is_success().then(|| fields.project(&self.body)).flatten() {
            Some(body) => Self { body: Bytes::from(body), ..self },
            None => self,
        }
    }

    pub(crate) fn is_from_cache(&self) -> bool {
        self.cache_status == CacheStatus::Hit
    }

    pub(crate) fn cache_status(&self) -> CacheStatus {
        self.cache_status
    }

    pub(crate) fn cache_size(&self) -> usize {
        self.body.len() + self.headers.iter().map(|(name, value)| name.as_str().len() + value.as_bytes().len()).sum::<usize>() + CACHE_ENTRY_OVERHEAD
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_proxy_headers_preserve_payload_and_cache_source() {
        let response = ProxyResponse::with_content_type(200, Bytes::from_static(b"body"), JSON_CONTENT_TYPE);
        for (status, value, cached) in [(CacheStatus::Hit, "hit", true), (CacheStatus::Miss, "miss", false), (CacheStatus::Partial, "partial", false)] {
            let annotated = response.clone().with_proxy_headers("request-id", Duration::from_millis(42), status);
            assert_eq!(annotated.status, response.status);
            assert_eq!(annotated.body, response.body);
            assert_eq!(annotated.is_from_cache(), cached);
            assert_eq!(
                annotated.headers,
                HeaderMap::from_iter([
                    (CONTENT_TYPE, JSON_HEADER),
                    (X_REQUEST_ID, HeaderValue::from_static("request-id")),
                    (X_UPSTREAM_LATENCY, HeaderValue::from_static("42ms")),
                    (X_CACHE, HeaderValue::from_static(value)),
                ])
            );
        }
    }

    #[test]
    fn test_content_type_preserves_valid_values_and_json_fallback() {
        for (content_type, expected) in [(JSON_CONTENT_TYPE, JSON_CONTENT_TYPE), ("text/plain; charset=utf-8", "text/plain; charset=utf-8"), ("invalid\nheader", JSON_CONTENT_TYPE)] {
            let response = ProxyResponse::with_content_type(201, Bytes::from_static(b"body"), content_type);
            assert_eq!(response.status, 201);
            assert_eq!(response.body, Bytes::from_static(b"body"));
            assert_eq!(response.headers, HeaderMap::from_iter([(CONTENT_TYPE, HeaderValue::from_str(expected).unwrap())]));
            assert!(!response.is_from_cache());
        }
    }

    #[test]
    fn test_cache_size() {
        let content_type = "application/json";
        let response = ProxyResponse::with_content_type(200, Bytes::from_static(b"hello world"), content_type);

        assert_eq!(response.cache_size(), "hello world".len() + "content-type".len() + content_type.len() + CACHE_ENTRY_OVERHEAD);
    }
}
