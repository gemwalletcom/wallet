use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts, OriginalUri};
use http::request::Parts;
use primitives::WebhookKind;
use serde::Deserialize;
use services::access::AccessClient;

use crate::auth::api_client::bearer_secret;
use crate::error::ApiError;
use crate::request::Path;

pub struct FiatWebhook;
pub struct SupportWebhook;
pub struct TransactionWebhook;

#[derive(Deserialize)]
pub struct WebhookPath {
    pub sender: String,
    secret: Option<String>,
}

impl WebhookPath {
    fn secret<'a>(&'a self, parts: &'a Parts) -> Result<&'a str, ApiError> {
        match &self.secret {
            Some(secret) => Ok(secret),
            None => bearer_secret(parts),
        }
    }
}

async fn authorize<S>(parts: &mut Parts, state: &S, kind: WebhookKind) -> Result<(), ApiError>
where
    S: Send + Sync,
    Arc<AccessClient>: FromRef<S>,
{
    let Path(path): Path<WebhookPath> = Path::from_request_parts(parts, state).await?;
    let allowed = Arc::<AccessClient>::from_ref(state)
        .is_webhook_sender_allowed(path.secret(parts)?, kind, &path.sender)
        .await
        .map_err(|error| ApiError::internal(format!("Failed to load webhook endpoint: {error}")))?;
    if !allowed {
        return Err(ApiError::not_found("Webhook endpoint not found"));
    }
    Ok(())
}

permission!(FiatWebhook, WebhookKind::Fiat);
permission!(SupportWebhook, WebhookKind::Support);
permission!(TransactionWebhook, WebhookKind::Transactions);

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

    use super::{WebhookPath, WebhookRequest};

    #[test]
    fn test_webhook_path_secret() {
        let path = |secret: Option<&str>| WebhookPath {
            sender: "banxa".to_string(),
            secret: secret.map(str::to_string),
        };
        let parts = |authorization: &str| Request::builder().header(AUTHORIZATION, authorization).body(()).unwrap().into_parts().0;

        assert_eq!(path(Some("path")).secret(&parts("Bearer header")).unwrap(), "path");
        assert_eq!(path(None).secret(&parts("Bearer header")).unwrap(), "header");
        assert_eq!(path(None).secret(&parts("Basic header")).unwrap_err().status, StatusCode::UNAUTHORIZED);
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
