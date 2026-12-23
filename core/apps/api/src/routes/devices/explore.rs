use std::sync::Arc;

use axum::extract::State;
use primitives::ExploreResponse;
use services::explore::ExploreClient;

use crate::auth::device::AuthenticatedDevice;
use crate::error::ApiError;
use crate::response::ApiResponse;

pub async fn get_explore(_device: AuthenticatedDevice, State(client): State<Arc<ExploreClient>>) -> Result<ApiResponse<ExploreResponse>, ApiError> {
    Ok(client.get_explore().await?.into())
}
