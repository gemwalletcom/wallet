pub mod model;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;

use std::sync::{Arc, Mutex};

use gem_spark::LightningSend;
use primitives::{AccountStatuses, AddressStatus, AssetId, Chain, PerpetualAccountMode, WalletId};

use strum::AsRefStr;

use crate::services::error::GemServiceError;
pub use model::GemDiscoveryStep;
pub use store::GemWalletPreferencesStore;

#[derive(Debug, Clone, Copy, AsRefStr)]
#[strum(serialize_all = "snake_case")]
enum WalletPreferenceKey {
    AssetsTimestamp,
    #[strum(serialize = "transactions_timestamp_v1")]
    TransactionsTimestamp,
    #[strum(serialize = "transactions_for_asset_v1")]
    TransactionsForAssetTimestamp,
    NotificationsTimestamp,
    CompleteInitialLoadAssets,
    CompleteInitialLoadTransactions,
    CompleteInitialLoadNfts,
    CompleteInitialWalletConfiguration,
    AccountStatuses,
    PerpetualAccountMode,
    LightningSends,
}

#[uniffi::export(rust, foreign)]
pub trait GemInitialLoadObserver: Send + Sync {
    fn on_initial_load_changed(&self);
}

#[derive(uniffi::Object)]
pub struct GemWalletPreferencesService {
    store: Arc<dyn GemWalletPreferencesStore>,
    initial_load_observer: Mutex<Option<Arc<dyn GemInitialLoadObserver>>>,
}

#[uniffi::export]
impl GemWalletPreferencesService {
    #[uniffi::constructor]
    pub fn new(store: Arc<dyn GemWalletPreferencesStore>) -> Self {
        Self {
            store,
            initial_load_observer: Mutex::new(None),
        }
    }

    pub fn set_initial_load_observer(&self, observer: Arc<dyn GemInitialLoadObserver>) {
        *self.initial_load_observer.lock().unwrap() = Some(observer);
    }
}

impl GemWalletPreferencesService {
    pub fn get_perpetual_account_mode(&self, wallet_id: WalletId) -> PerpetualAccountMode {
        self.store
            .get(wallet_id, WalletPreferenceKey::PerpetualAccountMode.as_ref().to_string())
            .and_then(|value| value.parse().ok())
            .unwrap_or(PerpetualAccountMode::Standard)
    }

    pub fn get_assets_timestamp(&self, wallet_id: WalletId) -> u64 {
        self.get_timestamp(wallet_id, WalletPreferenceKey::AssetsTimestamp)
    }

    pub fn is_initial_load_completed(&self, wallet_id: WalletId, step: GemDiscoveryStep) -> bool {
        self.get_flag(wallet_id, initial_load_key(step))
    }
}

impl GemWalletPreferencesService {
    pub(crate) fn get_lightning_sends(&self, wallet_id: WalletId) -> Result<Vec<LightningSend>, GemServiceError> {
        self.store
            .get(wallet_id, WalletPreferenceKey::LightningSends.as_ref().to_string())
            .map_or(Ok(vec![]), |value| serde_json::from_str(&value).map_err(GemServiceError::core))
    }

    pub(crate) fn set_lightning_sends(&self, wallet_id: WalletId, sends: &[LightningSend]) -> Result<(), GemServiceError> {
        self.set_value(wallet_id, WalletPreferenceKey::LightningSends.as_ref().to_string(), serde_json::to_string(sends).map_err(GemServiceError::core)?)
    }

    pub fn reset_transactions_timestamp(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        self.store.set(wallet_id.clone(), WalletPreferenceKey::TransactionsTimestamp.as_ref().to_string(), 0.to_string())?;
        self.store.set(wallet_id, WalletPreferenceKey::CompleteInitialLoadTransactions.as_ref().to_string(), "false".to_string())
    }

    pub fn delete_preferences(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        self.store.delete_preferences(wallet_id)?;
        self.notify_initial_load();
        Ok(())
    }

    pub fn set_assets_timestamp(&self, wallet_id: WalletId, timestamp: u64) -> Result<(), GemServiceError> {
        self.set_value(wallet_id, WalletPreferenceKey::AssetsTimestamp.as_ref().to_string(), timestamp.to_string())?;
        self.notify_initial_load();
        Ok(())
    }

    pub fn get_transactions_timestamp(&self, wallet_id: WalletId, asset_id: Option<AssetId>) -> u64 {
        self.get_timestamp_key(wallet_id, transactions_key(asset_id))
    }

    pub fn set_transactions_timestamp(&self, wallet_id: WalletId, asset_id: Option<AssetId>, timestamp: u64) -> Result<(), GemServiceError> {
        self.set_value(wallet_id, transactions_key(asset_id), timestamp.to_string())
    }

    pub fn get_notifications_timestamp(&self, wallet_id: WalletId) -> u64 {
        self.get_timestamp(wallet_id, WalletPreferenceKey::NotificationsTimestamp)
    }

    pub fn set_notifications_timestamp(&self, wallet_id: WalletId, timestamp: u64) -> Result<(), GemServiceError> {
        self.store.set(wallet_id, WalletPreferenceKey::NotificationsTimestamp.as_ref().to_string(), timestamp.to_string())
    }

    pub fn set_initial_load_completed(&self, wallet_id: WalletId, step: GemDiscoveryStep) -> Result<(), GemServiceError> {
        self.set_flag(wallet_id, initial_load_key(step))?;
        self.notify_initial_load();
        Ok(())
    }

    pub fn is_wallet_configuration_completed(&self, wallet_id: WalletId) -> bool {
        self.get_flag(wallet_id, WalletPreferenceKey::CompleteInitialWalletConfiguration)
    }

    pub fn set_wallet_configuration_completed(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        self.set_flag(wallet_id, WalletPreferenceKey::CompleteInitialWalletConfiguration)
    }

    pub fn get_account_statuses(&self, wallet_id: WalletId) -> Vec<AccountStatuses> {
        self.store
            .get(wallet_id, WalletPreferenceKey::AccountStatuses.as_ref().to_string())
            .and_then(|value| serde_json::from_str(&value).ok())
            .unwrap_or_default()
    }

    pub fn set_account_statuses(&self, wallet_id: WalletId, accounts: &[AccountStatuses]) -> Result<(), GemServiceError> {
        let value = serde_json::to_string(accounts).map_err(|error| GemServiceError::InvalidInput { msg: error.to_string() })?;
        self.set_value(wallet_id, WalletPreferenceKey::AccountStatuses.as_ref().to_string(), value)
    }

    pub fn has_account_status(&self, wallet_id: WalletId, chain: Chain, status: AddressStatus) -> bool {
        self.get_account_statuses(wallet_id).iter().any(|account| account.chain == chain && account.statuses.contains(&status))
    }

    pub fn complete_initial_synchronization(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        self.set_flag(wallet_id.clone(), WalletPreferenceKey::CompleteInitialWalletConfiguration)?;
        for step in [GemDiscoveryStep::Assets, GemDiscoveryStep::Transactions, GemDiscoveryStep::Nfts] {
            self.set_flag(wallet_id.clone(), initial_load_key(step))?;
        }
        self.notify_initial_load();
        Ok(())
    }

    pub fn set_perpetual_account_mode(&self, wallet_id: WalletId, mode: PerpetualAccountMode) -> Result<(), GemServiceError> {
        self.set_value(wallet_id, WalletPreferenceKey::PerpetualAccountMode.as_ref().to_string(), mode.as_ref().to_string())
    }

    fn notify_initial_load(&self) {
        let observer = self.initial_load_observer.lock().unwrap().clone();
        if let Some(observer) = observer {
            observer.on_initial_load_changed();
        }
    }

    fn get_timestamp(&self, wallet_id: WalletId, key: WalletPreferenceKey) -> u64 {
        self.get_timestamp_key(wallet_id, key.as_ref().to_string())
    }

    fn get_timestamp_key(&self, wallet_id: WalletId, key: String) -> u64 {
        crate::services::clock::parse_timestamp_or_zero(self.store.get(wallet_id, key))
    }

    fn get_flag(&self, wallet_id: WalletId, key: WalletPreferenceKey) -> bool {
        self.store.get(wallet_id, key.as_ref().to_string()).as_deref() == Some("true")
    }

    fn set_flag(&self, wallet_id: WalletId, key: WalletPreferenceKey) -> Result<(), GemServiceError> {
        self.set_value(wallet_id, key.as_ref().to_string(), "true".to_string())
    }

    fn set_value(&self, wallet_id: WalletId, key: String, value: String) -> Result<(), GemServiceError> {
        if self.store.get(wallet_id.clone(), key.clone()).as_deref() == Some(value.as_str()) {
            return Ok(());
        }
        self.store.set(wallet_id, key, value)
    }
}

fn transactions_key(asset_id: Option<AssetId>) -> String {
    match asset_id {
        Some(asset_id) => format!("{}_{asset_id}", WalletPreferenceKey::TransactionsForAssetTimestamp.as_ref()),
        None => WalletPreferenceKey::TransactionsTimestamp.as_ref().to_string(),
    }
}

fn initial_load_key(step: GemDiscoveryStep) -> WalletPreferenceKey {
    match step {
        GemDiscoveryStep::Assets => WalletPreferenceKey::CompleteInitialLoadAssets,
        GemDiscoveryStep::Transactions => WalletPreferenceKey::CompleteInitialLoadTransactions,
        GemDiscoveryStep::Nfts => WalletPreferenceKey::CompleteInitialLoadNfts,
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::MemoryWalletPreferencesStore;
    use super::*;
    use primitives::Chain;

    #[derive(Default)]
    struct CountingObserver(std::sync::atomic::AtomicUsize);

    impl GemInitialLoadObserver for CountingObserver {
        fn on_initial_load_changed(&self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn test_the_observer_hears_every_write_the_initial_loading_row_reads() {
        let service = GemWalletPreferencesService::new(Arc::new(MemoryWalletPreferencesStore::default()));
        let observer = Arc::new(CountingObserver::default());
        service.set_initial_load_observer(observer.clone());
        let wallet_id = WalletId::Multicoin("0x1".into());
        let count = || observer.0.load(std::sync::atomic::Ordering::SeqCst);

        service.set_assets_timestamp(wallet_id.clone(), 1).unwrap();
        service.set_initial_load_completed(wallet_id.clone(), GemDiscoveryStep::Assets).unwrap();
        service.complete_initial_synchronization(wallet_id.clone()).unwrap();
        service.delete_preferences(wallet_id.clone()).unwrap();
        assert_eq!(count(), 4);

        service.set_notifications_timestamp(wallet_id, 1).unwrap();
        assert_eq!(count(), 4, "a write the loading row never reads stays silent");
    }

    #[test]
    fn test_wallet_preferences_keys_and_clear() {
        let store = Arc::new(MemoryWalletPreferencesStore::default());
        let service = GemWalletPreferencesService::new(store.clone());
        let wallet = WalletId::Multicoin("0x1".into());
        let other = WalletId::Multicoin("0x2".into());
        let asset_id = AssetId::from_chain(Chain::Ethereum);

        assert_eq!(service.get_transactions_timestamp(wallet.clone(), None), 0);
        service.set_transactions_timestamp(wallet.clone(), Some(asset_id.clone()), 42).unwrap();
        service.set_transactions_timestamp(wallet.clone(), None, 7).unwrap();
        let writes = *store.writes.lock().unwrap();
        service.set_transactions_timestamp(wallet.clone(), None, 7).unwrap();
        assert_eq!(*store.writes.lock().unwrap(), writes);
        assert_eq!(service.get_transactions_timestamp(wallet.clone(), Some(asset_id)), 42);
        assert_eq!(service.get_transactions_timestamp(wallet.clone(), None), 7);

        let steps = [GemDiscoveryStep::Assets, GemDiscoveryStep::Transactions, GemDiscoveryStep::Nfts];
        assert_eq!(steps.map(|step| service.is_initial_load_completed(wallet.clone(), step)), [false; 3]);
        service.complete_initial_synchronization(wallet.clone()).unwrap();
        assert_eq!(steps.map(|step| service.is_initial_load_completed(wallet.clone(), step)), [true; 3]);
        assert!(service.is_wallet_configuration_completed(wallet.clone()));
        assert!(!service.is_wallet_configuration_completed(other.clone()));

        service.set_account_statuses(wallet.clone(), &[AccountStatuses::mock(Chain::Polygon, vec![AddressStatus::SmartAccount7702])]).unwrap();
        assert!(service.has_account_status(wallet.clone(), Chain::Polygon, AddressStatus::SmartAccount7702));
        assert!(!service.has_account_status(wallet.clone(), Chain::Polygon, AddressStatus::ExternallyControlled));
        assert!(!service.has_account_status(wallet.clone(), Chain::Ethereum, AddressStatus::SmartAccount7702));

        service.set_perpetual_account_mode(wallet.clone(), PerpetualAccountMode::Unified).unwrap();
        assert_eq!(service.get_perpetual_account_mode(wallet.clone()), PerpetualAccountMode::Unified);
        assert_eq!(service.get_perpetual_account_mode(other), PerpetualAccountMode::Standard);

        service.delete_preferences(wallet.clone()).unwrap();
        assert_eq!(service.get_transactions_timestamp(wallet.clone(), None), 0);
        assert!(!service.is_wallet_configuration_completed(wallet.clone()));
        assert_eq!(service.get_account_statuses(wallet), vec![]);
    }
}
