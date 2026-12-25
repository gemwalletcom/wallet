use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{FromRef, State};
use axum::middleware::from_fn_with_state;
use axum::routing::{MethodRouter, post};
use fiat::FiatWebhookRequest;
use primitives::{TransactionId, WebhookKind};
use services::fiat::FiatClient;
use services::webhooks::{SupportWebhookError, WebhooksClient};

use crate::auth::webhook::{WebhookAuth, WebhookPath, WebhookRequest, webhook_auth};
use crate::error::ApiError;
use crate::request::{Json, Path};
use crate::response::ApiResponse;
use crate::state::AppState;

pub fn public_router(state: &AppState) -> Router<AppState> {
    router(state, WebhookKind::Fiat, post(create_fiat_webhook)).merge(router(state, WebhookKind::Support, post(create_support_webhook)))
}

pub fn admin_router(state: &AppState) -> Router<AppState> {
    router(state, WebhookKind::Transactions, post(create_transaction_webhook)).merge(router(state, WebhookKind::Support, post(create_support_webhook)))
}

fn router(state: &AppState, kind: WebhookKind, handler: MethodRouter<AppState>) -> Router<AppState> {
    let auth = WebhookAuth { access: Arc::from_ref(state), kind };
    let handler = handler.route_layer(from_fn_with_state(auth, webhook_auth));
    let path = format!("/webhooks/{}/{{sender}}", kind.as_ref());
    Router::new().route(&path, handler.clone()).route(&format!("{path}/{{secret}}"), handler)
}

async fn create_fiat_webhook(Path(path): Path<WebhookPath>, webhook_request: WebhookRequest, State(client): State<Arc<FiatClient>>, body: Bytes) -> Result<ApiResponse<bool>, ApiError> {
    let request = FiatWebhookRequest::new(body_text(body)?, webhook_request.headers, webhook_request.path).map_err(|_| ApiError::bad_request("Invalid webhook JSON"))?;
    client.publish_webhook(request, &path.sender).await?;
    Ok(true.into())
}

async fn create_support_webhook(webhook_request: WebhookRequest, State(client): State<Arc<WebhooksClient>>, body: Bytes) -> Result<ApiResponse<bool>, ApiError> {
    client.publish_support_webhook(&body_text(body)?, &webhook_request.headers).await.map_err(|error| match error {
        SupportWebhookError::Rejected(message) => ApiError::bad_request(message),
        SupportWebhookError::Publish(error) => ApiError::from(error),
    })?;
    Ok(true.into())
}

async fn create_transaction_webhook(State(client): State<Arc<WebhooksClient>>, Json(transaction_id): Json<TransactionId>) -> Result<ApiResponse<bool>, ApiError> {
    client.publish_broadcast_webhook(transaction_id).await?;
    Ok(true.into())
}

fn body_text(body: Bytes) -> Result<String, ApiError> {
    String::from_utf8(body.to_vec()).map_err(|_| ApiError::bad_request("Webhook body is not valid UTF-8"))
}
