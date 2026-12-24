pub mod rules;
#[cfg(test)]
pub(crate) mod testkit;

use crate::services::error::GemServiceError;
use primitives::{SECONDS_PER_DAY, Wallet, unix_seconds};
use std::sync::Arc;

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::services::banner::{GemBannerService, rules as banner_rules};

use crate::services::wallet_preferences::GemWalletPreferencesService;

#[derive(uniffi::Object)]
pub struct GemWalletConfigurationService {
    api: Arc<GemDeviceApiClient>,
    banners: Arc<GemBannerService>,
    preferences: Arc<GemWalletPreferencesService>,
}

#[uniffi::export]
impl GemWalletConfigurationService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemDeviceApiClient>, banners: Arc<GemBannerService>, preferences: Arc<GemWalletPreferencesService>) -> Self {
        Self { api, banners, preferences }
    }
}

impl GemWalletConfigurationService {
    pub async fn sync(&self, wallet: &Wallet) -> Result<(), GemServiceError> {
        if unix_seconds().map_err(GemServiceError::core)?.saturating_sub(self.preferences.get_wallet_configuration_timestamp(wallet.id.clone())) < SECONDS_PER_DAY {
            return Ok(());
        }
        self.refresh(wallet).await
    }

    pub async fn refresh(&self, wallet: &Wallet) -> Result<(), GemServiceError> {
        let wallet_id = wallet.id.clone();
        let result = self.api.client.get_wallet_configuration(wallet_id.id()).await.map_err(GemApiError::from)?;
        let accounts = result.configuration.accounts;
        for account in &accounts {
            for (key, is_active) in rules::status_banners(&wallet_id, account) {
                match is_active {
                    true => {
                        let state = banner_rules::default_state(key.event);
                        self.banners.set_banner_state(key, state).await?
                    }
                    false => self.banners.cancel_stored(key).await?,
                }
            }
        }
        let saved = self.preferences.get_account_statuses(wallet_id.clone());
        self.preferences.set_account_statuses(wallet_id.clone(), &rules::merged_account_statuses(saved, accounts))?;
        self.preferences.set_wallet_configuration_timestamp(wallet_id, unix_seconds().map_err(GemServiceError::core)?)
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use primitives::{AccountStatuses, AddressStatus, AssetId, BannerEvent, BannerState, Chain, Platform, WalletConfigurationResult, WalletType};

    use super::*;
    use crate::services::banner::testkit::MemoryBannerStore;
    use crate::services::banner::{GemBannerKey, GemBannerStore};
    use crate::testkit::TestAlienProvider;

    #[test]
    fn test_sync_checks_watch_only_wallet() {
        block_on(async {
            let wallet = Wallet {
                wallet_type: WalletType::View,
                ..Wallet::mock()
            };
            let result = WalletConfigurationResult::mock(wallet.id.clone());
            let provider = Arc::new(TestAlienProvider::with_json_by_path(200, &[("wallet-configuration", &serde_json::to_string(&result).unwrap())]));
            let service = GemWalletConfigurationService::mock(provider.clone());

            service.sync(&wallet).await.unwrap();

            assert_eq!(provider.requested_paths(), vec!["/v1/devices/wallet-configuration"]);
        })
    }

    #[test]
    fn test_refresh_checks_a_recently_checked_wallet() {
        block_on(async {
            let wallet = Wallet {
                wallet_type: WalletType::View,
                ..Wallet::mock()
            };
            let result = WalletConfigurationResult::mock(wallet.id.clone());
            let provider = Arc::new(TestAlienProvider::with_json_by_path(200, &[("wallet-configuration", &serde_json::to_string(&result).unwrap())]));
            let service = GemWalletConfigurationService::mock(provider.clone());
            service.preferences.set_wallet_configuration_timestamp(wallet.id.clone(), unix_seconds().unwrap()).unwrap();

            service.refresh(&wallet).await.unwrap();

            assert_eq!(provider.requested_paths(), vec!["/v1/devices/wallet-configuration"]);
        })
    }

    #[test]
    fn test_sync_asks_again_after_a_day() {
        block_on(async {
            let wallet = Wallet::mock();
            let result = WalletConfigurationResult::mock(wallet.id.clone());
            let provider = Arc::new(TestAlienProvider::with_json_by_path(200, &[("wallet-configuration", &serde_json::to_string(&result).unwrap())]));
            let service = GemWalletConfigurationService::mock(provider.clone());

            service.preferences.set_wallet_configuration_timestamp(wallet.id.clone(), unix_seconds().unwrap() - SECONDS_PER_DAY + 60).unwrap();
            service.sync(&wallet).await.unwrap();
            assert!(provider.requested_paths().is_empty());

            service.preferences.set_wallet_configuration_timestamp(wallet.id.clone(), unix_seconds().unwrap() - SECONDS_PER_DAY).unwrap();
            service.sync(&wallet).await.unwrap();
            service.sync(&wallet).await.unwrap();
            assert_eq!(provider.requested_paths(), vec!["/v1/devices/wallet-configuration"]);
        })
    }

    #[test]
    fn test_refresh_follows_the_account_control() {
        block_on(async {
            let wallet = Wallet::mock();
            let key = GemBannerKey {
                wallet_id: Some(wallet.id.clone()),
                asset_id: Some(AssetId::from_chain(Chain::Tron)),
                event: BannerEvent::AccountBlockedMultiSignature,
            };
            let banners = Arc::new(MemoryBannerStore::default());
            let preferences = Arc::new(GemWalletPreferencesService::mock());

            for (accounts, state, is_controlled) in [
                (vec![AccountStatuses::mock(Chain::Tron, vec![])], None, false),
                (vec![AccountStatuses::mock(Chain::Tron, vec![AddressStatus::ExternallyControlled])], Some(BannerState::AlwaysActive), true),
                (vec![], Some(BannerState::AlwaysActive), true),
                (vec![AccountStatuses::mock(Chain::Tron, vec![])], Some(BannerState::Cancelled), false),
            ] {
                let mut result = WalletConfigurationResult::mock(wallet.id.clone());
                result.configuration.accounts = accounts;
                let provider = Arc::new(TestAlienProvider::with_json_by_path(200, &[("wallet-configuration", &serde_json::to_string(&result).unwrap())]));
                let service = GemWalletConfigurationService::new(Arc::new(GemDeviceApiClient::mock(provider)), Arc::new(GemBannerService::new(banners.clone(), Platform::IOS)), preferences.clone());

                service.refresh(&wallet).await.unwrap();

                assert_eq!(banners.get_state(key.clone()).await.unwrap(), state);
                assert_eq!(preferences.has_account_status(wallet.id.clone(), Chain::Tron, AddressStatus::ExternallyControlled), is_controlled);
            }
        })
    }
}
