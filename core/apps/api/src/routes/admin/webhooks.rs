use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::routing::post;
use primitives::TransactionId;
use services::webhooks::WebhooksClient;

use crate::auth::webhook::TransactionWebhook;
use crate::error::ApiError;
use crate::request::Json;
use crate::response::ApiResponse;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/webhooks/transactions/{sender}", post(create_transaction_webhook))
}

async fn create_transaction_webhook(_permission: TransactionWebhook, State(client): State<Arc<WebhooksClient>>, Json(transaction_id): Json<TransactionId>) -> Result<ApiResponse<bool>, ApiError> {
    client.publish_broadcast_webhook(transaction_id).await?;
    Ok(true.into())
}
