use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::routing::post;
use fiat::FiatWebhookRequest;
use services::fiat::FiatClient;
use services::webhooks::{SupportWebhookError, WebhooksClient};

use crate::auth::webhook::{FiatWebhook, SupportWebhook, WebhookPath, WebhookRequest};
use crate::error::ApiError;
use crate::request::Path;
use crate::response::ApiResponse;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/webhooks/fiat/{sender}/{secret}", post(create_fiat_webhook))
        .route("/webhooks/fiat/{sender}", post(create_fiat_webhook))
        .route("/webhooks/support/{sender}/{secret}", post(create_support_webhook))
        .route("/webhooks/support/{sender}", post(create_support_webhook))
}

fn body_text(body: Bytes) -> Result<String, ApiError> {
    String::from_utf8(body.to_vec()).map_err(|_| ApiError::bad_request("Webhook body is not valid UTF-8"))
}

async fn create_fiat_webhook(_permission: FiatWebhook, Path(path): Path<WebhookPath>, webhook_request: WebhookRequest, State(client): State<Arc<FiatClient>>, body: Bytes) -> Result<ApiResponse<bool>, ApiError> {
    let request = FiatWebhookRequest::new(body_text(body)?, webhook_request.headers, webhook_request.path).map_err(|_| ApiError::bad_request("Invalid webhook JSON"))?;
    client.publish_webhook(request, &path.sender).await?;
    Ok(true.into())
}

async fn create_support_webhook(_permission: SupportWebhook, webhook_request: WebhookRequest, State(client): State<Arc<WebhooksClient>>, body: Bytes) -> Result<ApiResponse<bool>, ApiError> {
    client.publish_support_webhook(&body_text(body)?, &webhook_request.headers).await.map_err(|error| match error {
        SupportWebhookError::Rejected(message) => ApiError::bad_request(message),
        SupportWebhookError::Publish(error) => ApiError::from(error),
    })?;
    Ok(true.into())
}
