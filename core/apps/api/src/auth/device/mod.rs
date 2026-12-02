mod error;
mod guards;
mod middleware;

use std::time::Duration;

pub use error::DeviceError;
pub use guards::{AuthenticatedDevice, AuthenticatedDeviceWallet, DeviceBody, DeviceJson, PublicWallet, VerifiedDeviceId, WalletSigned};
pub use middleware::{DeviceAuth, DeviceAuthScheme, SignedPath, VerifiedRequest, device_auth};

pub const DEVICE_ID_LENGTH: usize = 64;

pub struct DeviceAuthConfig {
    pub tolerance: Duration,
}

impl DeviceAuthConfig {
    pub fn new(tolerance: Duration) -> Self {
        Self { tolerance }
    }
}
