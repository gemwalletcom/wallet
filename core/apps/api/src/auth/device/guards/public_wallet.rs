use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts};
use http::request::Parts;
use services::devices::{DevicesClient, WalletRecord};

use super::{DeviceError, verified, wallet_id};
use crate::error::ApiError;

pub struct PublicWallet(pub WalletRecord);

impl<S> FromRequestParts<S> for PublicWallet
where
    S: Send + Sync,
    Arc<DevicesClient>: FromRef<S>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let request = verified(parts)?;
        match Arc::<DevicesClient>::from_ref(state).find_wallet(wallet_id(&request)?).await {
            Ok(Some(wallet)) => Ok(Self(wallet)),
            Ok(None) => Err(ApiError::not_found(DeviceError::WalletNotFound.to_string())),
            Err(_) => Err(ApiError::internal(DeviceError::DatabaseError.to_string())),
        }
    }
}
