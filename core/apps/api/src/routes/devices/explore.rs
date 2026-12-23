use std::sync::Arc;

use axum::extract::State;
use primitives::{ChartPeriod, ChartValue, ExploreResponse};
use services::explore::ExploreClient;

use crate::auth::device::AuthenticatedDevice;
use crate::error::ApiError;
use crate::request::{ChartPeriodQuery, MarketMetricParam, Path, Query};
use crate::response::ApiResponse;

pub async fn get_explore(_device: AuthenticatedDevice, State(client): State<Arc<ExploreClient>>) -> Result<ApiResponse<ExploreResponse>, ApiError> {
    Ok(client.get_explore().await?.into())
}

pub async fn get_explore_chart(_device: AuthenticatedDevice, Path(metric): Path<MarketMetricParam>, Query(query): Query<ChartPeriodQuery>, State(client): State<Arc<ExploreClient>>) -> Result<ApiResponse<Vec<ChartValue>>, ApiError> {
    let period = query.period.map(|period| period.0).unwrap_or(ChartPeriod::Day);
    Ok(client.get_chart(metric.0, period).await?.into())
}
