use axum::body::Bytes;
use axum::extract::FromRequestParts;
use http::request::Parts;

use super::verified;
use crate::error::ApiError;

pub struct DeviceBody(pub Bytes);

impl<S: Send + Sync> FromRequestParts<S> for DeviceBody {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(verified(parts)?.body))
    }
}
