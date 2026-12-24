use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::routing::post;
use fiat::FiatWebhookRequest;
use primitives::WebhookKind;
use services::access::AccessClient;
use services::fiat::FiatClient;
use services::webhooks::{SupportWebhookError, WebhooksClient};

use crate::auth::webhook::{WebhookRequest, WebhookSender};
use crate::error::ApiError;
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

async fn create_fiat_webhook(sender: WebhookSender, webhook_request: WebhookRequest, State(access): State<Arc<AccessClient>>, State(client): State<Arc<FiatClient>>, body: Bytes) -> Result<ApiResponse<bool>, ApiError> {
    sender.authorize(&access, WebhookKind::Fiat).await?;
    let request = FiatWebhookRequest::new(body_text(body)?, webhook_request.headers, webhook_request.path).map_err(|_| ApiError::bad_request("Invalid webhook JSON"))?;
    client.publish_webhook(request, &sender.name).await?;
    Ok(true.into())
}

async fn create_support_webhook(sender: WebhookSender, webhook_request: WebhookRequest, State(access): State<Arc<AccessClient>>, State(client): State<Arc<WebhooksClient>>, body: Bytes) -> Result<ApiResponse<bool>, ApiError> {
    sender.authorize(&access, WebhookKind::Support).await?;
    client.publish_support_webhook(&body_text(body)?, &webhook_request.headers).await.map_err(|error| match error {
        SupportWebhookError::Rejected(message) => ApiError::bad_request(message),
        SupportWebhookError::Publish(error) => ApiError::from(error),
    })?;
    Ok(true.into())
}
