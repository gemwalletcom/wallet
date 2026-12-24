use std::collections::HashMap;

use axum::extract::{FromRequestParts, OriginalUri};
use http::request::Parts;
use primitives::WebhookKind;
use serde::Deserialize;
use services::access::AccessClient;

use crate::auth::api_client::bearer_secret;
use crate::error::ApiError;
use crate::request::Path;

#[derive(Deserialize)]
struct WebhookPath {
    sender: String,
    secret: Option<String>,
}

pub struct WebhookSender {
    pub name: String,
    secret: String,
}

impl WebhookSender {
    pub async fn authorize(&self, access: &AccessClient, kind: WebhookKind) -> Result<(), ApiError> {
        let allowed = access
            .is_webhook_sender_allowed(&self.secret, kind, &self.name)
            .await
            .map_err(|error| ApiError::internal(format!("Failed to load webhook endpoint: {error}")))?;
        if !allowed {
            return Err(ApiError::not_found("Webhook endpoint not found"));
        }
        Ok(())
    }
}

impl<S: Send + Sync> FromRequestParts<S> for WebhookSender {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Path(WebhookPath { sender, secret }) = Path::from_request_parts(parts, state).await?;
        let secret = match secret {
            Some(secret) => secret,
            None => bearer_secret(parts)?.to_string(),
        };
        Ok(Self { name: sender, secret })
    }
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
    use http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::{WebhookRequest, WebhookSender};

    #[tokio::test]
    async fn test_webhook_sender() {
        let handler = post(|sender: WebhookSender| async move { format!("{} {}", sender.name, sender.secret) });
        let router = Router::new().route("/webhooks/fiat/{sender}/{secret}", handler.clone()).route("/webhooks/fiat/{sender}", handler);
        let request = |path: &str, authorization: &str| Request::post(path).header(AUTHORIZATION, authorization).body(Body::empty()).unwrap();

        for (path, authorization, status, body) in [
            ("/webhooks/fiat/banxa/path", "Bearer header", StatusCode::OK, "banxa path"),
            ("/webhooks/fiat/banxa", "Bearer header", StatusCode::OK, "banxa header"),
            ("/webhooks/fiat/banxa", "Basic header", StatusCode::UNAUTHORIZED, r#"{"error":{"message":"Invalid authorization format"}}"#),
        ] {
            let response = router.clone().oneshot(request(path, authorization)).await.unwrap();

            assert_eq!(response.status(), status);
            assert_eq!(response.into_body().collect().await.unwrap().to_bytes(), body);
        }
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
