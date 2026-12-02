use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts};
use http::request::Parts;
use primitives::{WalletId, WalletType};
use services::devices::{DeviceRecord, DeviceWalletLookup, DevicesClient};

use super::{DeviceError, verified, wallet_id};
use crate::error::ApiError;

pub struct AuthenticatedDeviceWallet {
    pub record: DeviceRecord,
    pub wallet_id: i32,
    pub wallet_identifier: WalletId,
    pub wallet_type: WalletType,
}

impl<S> FromRequestParts<S> for AuthenticatedDeviceWallet
where
    S: Send + Sync,
    Arc<DevicesClient>: FromRef<S>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let request = verified(parts)?;
        match Arc::<DevicesClient>::from_ref(state).find_device_wallet(&request.device_id, wallet_id(&request)?).await {
            Ok(DeviceWalletLookup::Found(record, wallet)) => Ok(Self {
                record,
                wallet_id: wallet.id,
                wallet_identifier: wallet.wallet_id,
                wallet_type: wallet.wallet_type,
            }),
            Ok(DeviceWalletLookup::DeviceNotFound) => Err(ApiError::not_found(DeviceError::DeviceNotFound.to_string())),
            Ok(DeviceWalletLookup::WalletNotFound) => Err(ApiError::not_found(DeviceError::WalletNotFound.to_string())),
            Ok(DeviceWalletLookup::WalletUnavailable) | Err(_) => Err(ApiError::internal(DeviceError::DatabaseError.to_string())),
        }
    }
}
