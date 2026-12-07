use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts};
use http::request::Parts;
use primitives::Version;
use services::devices::{DeviceRecord, DevicesClient};

use super::{DeviceError, verified};
use crate::error::ApiError;

#[derive(Clone)]
pub struct AuthenticatedDevice {
    pub record: DeviceRecord,
}

impl AuthenticatedDevice {
    pub fn version(&self) -> Result<Version, ApiError> {
        self.record.device.version.parse::<Version>().map_err(|error| ApiError::bad_request(error.to_string()))
    }
}

impl<S> FromRequestParts<S> for AuthenticatedDevice
where
    S: Send + Sync,
    Arc<DevicesClient>: FromRef<S>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let request = verified(parts)?;
        match Arc::<DevicesClient>::from_ref(state).find_device_record(&request.device_id).await {
            Ok(Some(record)) => Ok(Self { record }),
            Ok(None) => Err(ApiError::not_found(DeviceError::DeviceNotFound.to_string())),
            Err(_) => Err(ApiError::internal(DeviceError::DatabaseError.to_string())),
        }
    }
}
