use axum::extract::FromRequestParts;
use http::header::CONTENT_TYPE;
use http::request::Parts;
use serde::de::DeserializeOwned;

use super::verified;
use crate::error::ApiError;

pub struct DeviceJson<T>(T);

impl<T> DeviceJson<T> {
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T: DeserializeOwned, S: Send + Sync> FromRequestParts<S> for DeviceJson<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        json_body(parts).map(DeviceJson)
    }
}

pub(super) fn json_body<T: DeserializeOwned>(parts: &Parts) -> Result<T, ApiError> {
    if !has_json_content_type(parts) {
        return Err(ApiError::unsupported_media_type("Expected request with `Content-Type: application/json`"));
    }
    let request = verified(parts)?;
    serde_json::from_slice::<T>(&request.body).map_err(|_| ApiError::bad_request("Invalid JSON"))
}

fn has_json_content_type(parts: &Parts) -> bool {
    parts
        .headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.split(';').next().unwrap_or_default().trim().to_ascii_lowercase())
        .is_some_and(|media_type| media_type == "application/json" || (media_type.starts_with("application/") && media_type.ends_with("+json")))
}
