use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{FromRequestParts, OriginalUri, Request, State};
use axum::middleware::Next;
use axum::response::Response;
use http::HeaderMap;
use http::request::Parts;
use primitives::WebhookKind;
use serde::Deserialize;
use services::access::AccessClient;

use crate::auth::api_client::bearer_secret;
use crate::error::ApiError;
use crate::request::Path;

#[derive(Clone)]
pub struct WebhookAuth {
    pub access: Arc<AccessClient>,
    pub kind: WebhookKind,
}

#[derive(Deserialize)]
pub struct WebhookPath {
    pub sender: String,
    secret: Option<String>,
}

impl WebhookPath {
    fn secret<'a>(&'a self, headers: &'a HeaderMap) -> Result<&'a str, ApiError> {
        match &self.secret {
            Some(secret) => Ok(secret),
            None => bearer_secret(headers),
        }
    }
}

pub async fn webhook_auth(State(auth): State<WebhookAuth>, Path(path): Path<WebhookPath>, headers: HeaderMap, request: Request, next: Next) -> Result<Response, ApiError> {
    let allowed = auth
        .access
        .is_webhook_sender_allowed(path.secret(&headers)?, auth.kind, &path.sender)
        .await
        .map_err(|error| ApiError::internal(format!("Failed to load webhook endpoint: {error}")))?;
    if !allowed {
        return Err(ApiError::not_found("Webhook endpoint not found"));
    }
    Ok(next.run(request).await)
}

pub struct WebhookRequest {
    pub headers: HashMap<String, String>,
    pub path: String,
}

impl<S: Send + Sync> FromRequestParts<S> for WebhookRequest {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Ok(OriginalUri(uri)) = OriginalUri::from_request_parts(parts, state).await;
        let headers = parts
            .headers
            .iter()
            .filter_map(|(name, value)| value.to_str().ok().map(|value| (name.as_str().to_ascii_lowercase(), value.to_string())))
            .collect();
        Ok(Self { headers, path: uri.path().to_string() })
    }
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::routing::post;
    use http::header::AUTHORIZATION;
    use http::{HeaderMap, HeaderValue, Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::{WebhookPath, WebhookRequest};

    #[test]
    fn test_webhook_path_secret() {
        let path = |secret: Option<&str>| WebhookPath {
            sender: "banxa".to_string(),
            secret: secret.map(str::to_string),
        };
        let headers = |authorization: &str| HeaderMap::from_iter([(AUTHORIZATION, HeaderValue::from_str(authorization).unwrap())]);

        assert_eq!(path(Some("path")).secret(&headers("Bearer header")).unwrap(), "path");
        assert_eq!(path(None).secret(&headers("Bearer header")).unwrap(), "header");
        assert_eq!(path(None).secret(&headers("Basic header")).unwrap_err().status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_webhook_request() {
        let webhooks = Router::new()
            .route("/webhooks/{kind}/{sender}/{secret}", post(|request: WebhookRequest| async move { request.path }))
            .route("/webhooks/{kind}/{sender}", post(|request: WebhookRequest| async move { request.path }));
        let router = Router::new().nest("/v1", webhooks);

        for path in ["/v1/webhooks/fiat/banxa/secret", "/v1/webhooks/fiat/banxa"] {
            let response = router.clone().oneshot(Request::post(format!("{path}?query=ignored")).body(Body::empty()).unwrap()).await.unwrap();

            assert_eq!(response.into_body().collect().await.unwrap().to_bytes(), path);
        }
    }
}
