use std::sync::Arc;

use axum::extract::State;
use primitives::ExploreResponse;
use services::explore::ExploreClient;
use services::prices::PriceClient;

use crate::auth::device::AuthenticatedDevice;
use crate::error::ApiError;
use crate::request::{CurrencyQuery, Query};
use crate::response::ApiResponse;

pub async fn get_explore(_device: AuthenticatedDevice, Query(query): Query<CurrencyQuery>, State(client): State<Arc<ExploreClient>>, State(prices): State<Arc<PriceClient>>) -> Result<ApiResponse<ExploreResponse>, ApiError> {
    let rate = prices.get_fiat_rate(&query.currency.0).await?.rate;
    Ok(client.get_explore(rate).await?.into())
}
