mod body;
mod device;
mod device_id;
mod device_wallet;
mod json;
mod public_wallet;
mod wallet_signed;

use http::request::Parts;

use super::{DeviceError, VerifiedRequest};
use crate::error::ApiError;

pub use body::DeviceBody;
pub use device::AuthenticatedDevice;
pub use device_id::VerifiedDeviceId;
pub use device_wallet::AuthenticatedDeviceWallet;
pub use json::DeviceJson;
pub use public_wallet::PublicWallet;
pub use wallet_signed::WalletSigned;

fn verified(parts: &Parts) -> Result<VerifiedRequest, ApiError> {
    parts.extensions.get::<VerifiedRequest>().cloned().ok_or_else(|| ApiError::internal("Device authentication is not configured for this route"))
}

fn wallet_id(request: &VerifiedRequest) -> Result<&str, ApiError> {
    request.wallet_id.as_deref().ok_or_else(|| ApiError::unauthorized(DeviceError::MissingWalletId.to_string()))
}
