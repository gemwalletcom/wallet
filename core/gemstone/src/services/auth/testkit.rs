use std::sync::Arc;

use super::GemAuthService;
use crate::api::GemDeviceApiClient;
use crate::services::device::GemDeviceKeyService;
use crate::services::wallet::testkit::WalletTestkit;

impl GemAuthService {
    pub fn mock(api: Arc<GemDeviceApiClient>, wallets: &WalletTestkit) -> Self {
        Self::new(api, wallets.keystore.clone(), wallets.passwords.clone(), Arc::new(GemDeviceKeyService::mock()))
    }
}
