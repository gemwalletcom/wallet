pub mod admin;
pub mod devices;
pub mod fiat_rates;
pub mod public;
mod root;
mod webhooks;

pub use root::get_metrics;

use axum::extract::{DefaultBodyLimit, Request};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{Router, body::Body};
use gem_auth::{DeviceSignature, parse_device_auth};
use gem_tracing::{error_fields, info_with_fields};
use http::header::{AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use http::{HeaderMap, StatusCode};
use http_server::{ErrorBody, HttpMetrics, catch_panic_layer, status_message, timeout_layer, with_security_headers};
use settings::ServerRequest;

use crate::error::ApiError;
use crate::state::AppState;

const WEBHOOK_PATH_PREFIX: &str = "/v1/webhooks/";
const WEBHOOK_SECRET_SEGMENT: usize = 5;
const SEARCH_QUERY_PARAM: &str = "query";
const REDACTED: &str = "[redacted]";

pub fn router(state: AppState, request: &ServerRequest, http_metrics: &HttpMetrics) -> Router {
    let routes = Router::new()
        .nest("/v1", public::router().merge(webhooks::public_router(&state)))
        .nest("/v1/devices", devices::v1_router(&state, request.limit))
        .nest("/v2/devices", devices::v2_router(&state, request.limit)) // legacy: remove with /v2 and /v3
        .nest("/v3/devices", devices::v3_router(&state, request.limit)); // legacy: remove with /v2 and /v3
    serve_routes(routes, state, request, http_metrics)
}

pub fn admin_router(state: AppState, request: &ServerRequest, http_metrics: &HttpMetrics) -> Router {
    let routes = Router::new().nest("/v1", webhooks::admin_router(&state)).nest("/v1/admin", admin::router());
    serve_routes(routes, state, request, http_metrics)
}

fn serve_routes(routes: Router<AppState>, state: AppState, request: &ServerRequest, http_metrics: &HttpMetrics) -> Router {
    let router = Router::new()
        .merge(root::router())
        .merge(routes)
        .fallback(not_found)
        .method_not_allowed_fallback(not_found)
        .with_state(state)
        .layer(timeout_layer(request.timeout))
        .layer(DefaultBodyLimit::max(request.limit))
        .layer(catch_panic_layer())
        .layer(middleware::map_response(json_error_net))
        .layer(middleware::from_fn(log_failed_requests))
        .layer(http_metrics.layer());
    with_security_headers(router)
}

pub async fn not_found() -> ApiError {
    ApiError::from_status(StatusCode::NOT_FOUND)
}

pub async fn json_error_net(response: Response) -> Response {
    let status = response.status();
    let is_json = response.headers().get(CONTENT_TYPE).and_then(|value| value.to_str().ok()).is_some_and(|value| value.starts_with("application/json"));
    if status.is_success() || status == StatusCode::SWITCHING_PROTOCOLS || status.is_redirection() || is_json {
        return response;
    }
    let (parts, _) = response.into_parts();
    let mut replaced = ErrorBody::from_status(status).into_response();
    replaced.extensions_mut().extend(parts.extensions);
    replaced
}

pub async fn log_failed_requests(request: Request<Body>, next: Next) -> Response {
    let method = request.method().clone();
    let uri = request.uri().clone();
    let user_agent = request.headers().get(USER_AGENT).cloned();
    let headers = request.headers().clone();
    let response = next.run(request).await;
    let status = response.status();
    if status.is_success() || status == StatusCode::SWITCHING_PROTOCOLS {
        return response;
    }
    let error = response.extensions().get::<ApiError>();
    if error.is_none() && !status.is_server_error() {
        return response;
    }
    let uri = redacted_uri(uri.path(), uri.query());
    let user_agent = user_agent.as_ref().and_then(|value| value.to_str().ok()).unwrap_or("unknown");
    let device = device_fields(&headers);
    match error {
        Some(ApiError { detail: Some(detail), .. }) => error_fields!("Request failed", method = method.as_str(), uri = uri, status = status.as_u16(), error = format!("{detail}{device}"), user_agent = user_agent),
        _ => info_with_fields!(
            "Request failed",
            method = method.as_str(),
            uri = uri,
            status = status.as_u16(),
            error = format!("{}{device}", error.map_or_else(|| status_message(status), |error| error.message.clone())),
            user_agent = user_agent
        ),
    }
    response
}

fn device_fields(headers: &HeaderMap) -> String {
    let field = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let device = match field(AUTHORIZATION.as_str()).and_then(parse_device_auth) {
        Some(payload) => Some((payload.device_id, payload.wallet_id)),
        None => DeviceSignature::from_fields(field).map(|signature| (signature.device_id, signature.wallet_id)),
    };
    match device {
        Some((device_id, Some(wallet_id))) => format!(" device_id={device_id} wallet_id={wallet_id}"),
        Some((device_id, None)) => format!(" device_id={device_id}"),
        None => String::new(),
    }
}

fn redacted_uri(path: &str, query: Option<&str>) -> String {
    let path = if path.starts_with(WEBHOOK_PATH_PREFIX) && path.trim_end_matches('/').matches('/').count() >= WEBHOOK_SECRET_SEGMENT {
        let mut segments: Vec<&str> = path.split('/').collect();
        if let Some(secret) = segments.get_mut(WEBHOOK_SECRET_SEGMENT) {
            *secret = REDACTED;
        }
        segments.join("/")
    } else {
        path.to_string()
    };
    match query {
        Some(query) => format!("{path}?{}", redacted_query(query)),
        None => path,
    }
}

fn redacted_query(query: &str) -> String {
    query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((SEARCH_QUERY_PARAM, _)) => format!("{SEARCH_QUERY_PARAM}={REDACTED}"),
            _ => pair.to_string(),
        })
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    use super::{device_fields, redacted_uri};
    use gem_auth::{build_device_auth_header, device_public_key, sign_device_request};
    use http::header::AUTHORIZATION;
    use http::{HeaderMap, HeaderName, HeaderValue};
    use primitives::hex;
    use primitives::testkit::signer_mock::TEST_PRIVATE_KEY;

    #[test]
    fn test_redacted_uri() {
        assert_eq!(redacted_uri("/v1/webhooks/fiat/moonpay/s3cret", None), "/v1/webhooks/fiat/moonpay/[redacted]");
        assert_eq!(redacted_uri("/v1/webhooks/fiat/moonpay", Some("a=1")), "/v1/webhooks/fiat/moonpay?a=1");
        assert_eq!(redacted_uri("/v1/assets/ethereum", Some("currency=USD")), "/v1/assets/ethereum?currency=USD");
        assert_eq!(redacted_uri("/v1/search", Some("query=wc%3Atopic&chains=ethereum&limit=10")), "/v1/search?query=[redacted]&chains=ethereum&limit=10");
    }

    #[test]
    fn test_device_fields() {
        let device_id = hex::encode(device_public_key(&TEST_PRIVATE_KEY).unwrap());
        let authorization = |value: &str| HeaderMap::from_iter([(AUTHORIZATION, HeaderValue::from_str(value).unwrap())]);
        let legacy = |wallet_id: &str| authorization(&build_device_auth_header(&TEST_PRIVATE_KEY, "GET", "/v3/devices", wallet_id, &[], 1).unwrap());
        let signed = |wallet_id: Option<&str>| {
            sign_device_request(&TEST_PRIVATE_KEY, "GET", "/v1/devices", wallet_id, &[], 1)
                .unwrap()
                .into_iter()
                .map(|(name, value)| (HeaderName::try_from(name).unwrap(), HeaderValue::try_from(value).unwrap()))
                .collect::<HeaderMap>()
        };

        assert_eq!(device_fields(&legacy("")), format!(" device_id={device_id}"));
        assert_eq!(device_fields(&legacy("multicoin_0x1")), format!(" device_id={device_id} wallet_id=multicoin_0x1"));
        assert_eq!(device_fields(&signed(None)), format!(" device_id={device_id}"));
        assert_eq!(device_fields(&signed(Some("view_near_alice.near"))), format!(" device_id={device_id} wallet_id=view_near_alice.near"));
        assert_eq!(device_fields(&authorization("Bearer secret")), "");
        assert_eq!(device_fields(&HeaderMap::new()), "");
    }
}
