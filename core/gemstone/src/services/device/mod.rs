pub mod keys;
pub mod platform;
pub mod rules;
pub mod signer;
#[cfg(test)]
pub(crate) mod testkit;

use crate::services::error::GemServiceError;
use std::sync::Arc;

use primitives::{Device, DeviceLocale};

pub use keys::GemDeviceKeyService;
pub use platform::{GemDeviceInfo, GemDevicePlatform};
pub use signer::GemDeviceRequestSigner;

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::services::preferences::GemPreferencesService;
use crate::services::subscription::GemSubscriptionService;
use futures::lock::Mutex;
use gem_api::WalletRequestPreflight;
use gem_client::ClientError;
use std::sync::Weak;

#[derive(uniffi::Object)]
pub struct GemDeviceService {
    api: Arc<GemDeviceApiClient>,
    subscriptions: Arc<GemSubscriptionService>,
    platform: Arc<dyn GemDevicePlatform>,
    preferences: Arc<GemPreferencesService>,
    sync_lock: Mutex<()>,
}

#[uniffi::export]
impl GemDeviceService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemDeviceApiClient>, subscriptions: Arc<GemSubscriptionService>, platform: Arc<dyn GemDevicePlatform>, preferences: Arc<GemPreferencesService>) -> Self {
        Self {
            api,
            subscriptions,
            platform,
            preferences,
            sync_lock: Mutex::new(()),
        }
    }

    pub async fn synchronize_if_needed(&self) -> Result<(), GemServiceError> {
        let device = self.current_device().await?;
        if !self.needs_sync(device.clone()) {
            return Ok(());
        }
        let _guard = self.sync_lock.lock().await;
        if self.needs_sync(device.clone()) {
            self.sync(device).await?;
        }
        Ok(())
    }
}

impl GemDeviceService {
    pub async fn set_push_enabled(&self, enabled: bool) -> Result<(), GemServiceError> {
        self.preferences.set_push_notifications_declined(!enabled)?;
        self.preferences.set_push_notifications_enabled(enabled)?;
        self.synchronize_if_needed().await
    }

    pub async fn set_price_alerts_enabled(&self, enabled: bool) -> Result<(), GemServiceError> {
        if enabled {
            self.preferences.set_push_notifications_enabled(true)?;
        }
        self.preferences.set_price_alerts_enabled(enabled)?;
        self.synchronize_if_needed().await
    }

    pub async fn synchronize(&self) -> Result<Device, GemServiceError> {
        let _guard = self.sync_lock.lock().await;
        self.sync(self.current_device().await?).await
    }
}

impl GemDeviceService {
    async fn current_device(&self) -> Result<Device, GemServiceError> {
        let info = self.platform.device_info().await?;
        let is_push_enabled = self.platform.is_push_enabled().await?;
        let token = match is_push_enabled {
            true => self.platform.push_token().await?,
            false => String::new(),
        };
        Ok(Device {
            id: self.platform.device_id().await?,
            platform: info.platform,
            platform_store: info.platform_store,
            os: info.os,
            model: info.model,
            token,
            locale: DeviceLocale::from_locale_identifier(&info.locale_identifier),
            version: info.version,
            currency: self.platform.get_currency().await?,
            is_push_enabled,
            is_price_alerts_enabled: Some(self.preferences.is_price_alerts_enabled()),
            subscriptions_version: 0,
        })
    }

    fn needs_sync(&self, device: Device) -> bool {
        let local = Device {
            subscriptions_version: self.preferences.get_subscriptions_version(),
            ..device
        };
        match self.preferences.get_pushed_device() {
            Some(pushed) if self.preferences.is_device_registered() => rules::needs_sync(&pushed, &local),
            _ => true,
        }
    }

    async fn sync(&self, device: Device) -> Result<Device, GemServiceError> {
        let version = self.preferences.get_subscriptions_version();
        let published = self.preferences.get_pushed_device();
        let remote = self.get_or_create(&device).await?;
        if published.is_none() || remote.subscriptions_version != version {
            self.subscriptions.sync().await?;
        }

        let local = Device { subscriptions_version: version, ..device };
        let synced = if rules::needs_update(&remote, &local) {
            self.api.client.update_device(local.clone()).await.map_err(GemApiError::from)?
        } else {
            remote
        };
        self.preferences.set_pushed_device(&local)?;
        Ok(synced)
    }
}

impl GemDeviceService {
    async fn get_or_create(&self, device: &Device) -> Result<Device, GemServiceError> {
        let registered = self.preferences.is_device_registered() || self.api.client.is_device_registered().await.map_err(GemApiError::from)?;
        if registered {
            match self.api.client.get_device().await.map_err(GemApiError::from)? {
                Some(remote) => {
                    self.preferences.set_device_registered(true)?;
                    return Ok(remote);
                }
                None => self.preferences.set_device_registered(false)?,
            }
        }
        let added = self.api.client.add_device(Device { subscriptions_version: 0, ..device.clone() }).await.map_err(GemApiError::from)?;
        self.preferences.set_device_registered(true)?;
        Ok(added)
    }
}

#[derive(Debug)]
pub(crate) struct DeviceSyncPreflight {
    pub(crate) service: Weak<GemDeviceService>,
}

#[async_trait::async_trait]
impl WalletRequestPreflight for DeviceSyncPreflight {
    async fn prepare(&self) -> Result<(), ClientError> {
        let Some(service) = self.service.upgrade() else {
            return Ok(());
        };
        service.synchronize_if_needed().await.map_err(|error| ClientError::Network(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::preferences::testkit::MemoryPreferencesStore;
    use crate::services::wallet::testkit::MemoryWalletStore;
    use crate::services::wallet_session::GemWalletSessionService;
    use crate::testkit::TestAlienProvider;
    use futures::executor::block_on;
    use primitives::Wallet;

    fn synchronized_paths(preferences: Arc<GemPreferencesService>) -> Vec<String> {
        let remote = serde_json::to_string(&Device { subscriptions_version: 1, ..Device::mock() }).unwrap();
        let provider = Arc::new(TestAlienProvider::with_json_by_path(200, &[("devices/is-registered", "true"), ("devices/subscriptions", "[]"), ("/v1/devices", &remote)]));
        let api = Arc::new(GemDeviceApiClient::mock(provider.clone()));
        let session = Arc::new(GemWalletSessionService::mock(Arc::new(MemoryWalletStore::with_wallets(vec![Wallet::mock()])), None));
        block_on(GemDeviceService::mock(api, session, preferences).synchronize()).unwrap();
        provider.requested_paths()
    }

    #[test]
    fn test_a_record_this_install_never_published_gets_its_subscriptions_reconciled() {
        let preferences = Arc::new(GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default())));
        preferences.set_subscriptions_version(1).unwrap();

        let paths = synchronized_paths(preferences);

        assert!(paths.iter().any(|path| path.contains("devices/subscriptions")), "an equal version from another install hides its subscriptions: {paths:?}");
    }

    #[test]
    fn test_a_published_record_with_the_same_version_skips_subscriptions() {
        let preferences = Arc::new(GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default())));
        preferences.set_subscriptions_version(1).unwrap();
        preferences.set_device_registered(true).unwrap();
        preferences.set_pushed_device(&Device { subscriptions_version: 1, ..Device::mock() }).unwrap();

        let paths = synchronized_paths(preferences);

        assert!(!paths.iter().any(|path| path.contains("devices/subscriptions")), "{paths:?}");
    }

    fn version_change_paths(sync: impl FnOnce(&GemDeviceService)) -> Vec<String> {
        let preferences = Arc::new(GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default())));
        let session = Arc::new(GemWalletSessionService::mock(Arc::new(MemoryWalletStore::with_wallets(vec![Wallet::mock()])), None));
        let offline = GemDeviceService::mock(Arc::new(GemDeviceApiClient::mock(Arc::new(TestAlienProvider::with_status(500)))), session.clone(), preferences.clone());
        let published = Device {
            version: "0.9".into(),
            ..block_on(offline.current_device()).unwrap()
        };
        let provider = Arc::new(TestAlienProvider::with_json_by_path(200, &[("/v1/devices", &serde_json::to_string(&published).unwrap())]));
        preferences.set_device_registered(true).unwrap();
        preferences.set_pushed_device(&published).unwrap();
        sync(&GemDeviceService::mock(Arc::new(GemDeviceApiClient::mock(provider.clone())), session, preferences));
        provider.requested_paths()
    }

    #[test]
    fn test_a_new_app_version_does_not_hold_requests() {
        assert_eq!(version_change_paths(|service| block_on(service.synchronize_if_needed()).unwrap()), Vec::<String>::new());
    }

    #[test]
    fn test_app_start_publishes_a_new_app_version() {
        let paths = version_change_paths(|service| {
            block_on(service.synchronize()).unwrap();
        });

        assert_eq!(paths.iter().filter(|path| path.ends_with("/v1/devices")).count(), 2, "GET then PUT: {paths:?}");
    }
}
