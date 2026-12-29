use std::sync::Arc;

use axum::extract::State;
use primitives::{PortfolioAssets, PortfolioAssetsRequest};
use serde::Deserialize;
use services::portfolio::PortfolioClient;

use crate::auth::device::{AuthenticatedDevice, AuthenticatedDeviceWallet, DeviceJson};
use crate::error::ApiError;
use crate::request::{ChartPeriodParam, Query};
use crate::response::ApiResponse;

#[derive(Deserialize)]
pub struct PeriodQuery {
    period: ChartPeriodParam,
}

pub async fn get_portfolio_assets(_device: AuthenticatedDevice, Query(query): Query<PeriodQuery>, State(client): State<Arc<PortfolioClient>>, request: DeviceJson<PortfolioAssetsRequest>) -> Result<ApiResponse<PortfolioAssets>, ApiError> {
    Ok(client.get_portfolio_assets(request.into_inner().assets, query.period.0).await?.into())
}

pub async fn get_wallet_portfolio(
    device: AuthenticatedDeviceWallet,
    Query(query): Query<PeriodQuery>,
    State(client): State<Arc<PortfolioClient>>,
    request: DeviceJson<PortfolioAssetsRequest>,
) -> Result<ApiResponse<PortfolioAssets>, ApiError> {
    Ok(client.get_wallet_portfolio(device.record.id, device.wallet_id, request.into_inner().assets, query.period.0).await?.into())
}
