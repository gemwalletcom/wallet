use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::routing::post;
use primitives::{TransactionId, WebhookKind};
use services::access::AccessClient;
use services::webhooks::WebhooksClient;

use crate::auth::webhook::WebhookSender;
use crate::error::ApiError;
use crate::request::Json;
use crate::response::ApiResponse;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/webhooks/transactions/{sender}", post(create_transaction_webhook))
}

async fn create_transaction_webhook(sender: WebhookSender, State(access): State<Arc<AccessClient>>, State(client): State<Arc<WebhooksClient>>, Json(transaction_id): Json<TransactionId>) -> Result<ApiResponse<bool>, ApiError> {
    sender.authorize(&access, WebhookKind::Transactions).await?;
    client.publish_broadcast_webhook(transaction_id).await?;
    Ok(true.into())
}
