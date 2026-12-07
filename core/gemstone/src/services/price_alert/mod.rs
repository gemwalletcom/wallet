pub mod rules;
pub mod session;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;

use crate::models::list::{GemListRow, GemListRowIcon, GemListRowTitle, GemRowAction};
use crate::models::state::GemLoadState;
use crate::services::error::GemServiceError;
use crate::services::toast::GemToast;
use std::sync::Arc;

use primitives::{Asset, AssetId, Currency, PriceAlert};

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::services::amount::model::GemNumberFormat;
use crate::services::assets::GemAssetsService;
use crate::services::banner::GemNotificationPermissions;
use crate::services::device::GemDeviceService;
use crate::services::notifications::request_notification_permission;
use crate::services::preferences::GemPreferencesService;
use session::GemPriceAlertSession;

pub use store::GemPriceAlertStore;

#[derive(uniffi::Object)]
pub struct GemPriceAlertService {
    api: Arc<GemDeviceApiClient>,
    preferences: Arc<GemPreferencesService>,
    store: Arc<dyn GemPriceAlertStore>,
    assets: Arc<GemAssetsService>,
    device: Arc<GemDeviceService>,
    permissions: Arc<dyn GemNotificationPermissions>,
}

#[uniffi::export]
impl GemPriceAlertService {
    #[uniffi::constructor]
    pub fn new(
        api: Arc<GemDeviceApiClient>,
        preferences: Arc<GemPreferencesService>,
        store: Arc<dyn GemPriceAlertStore>,
        assets: Arc<GemAssetsService>,
        device: Arc<GemDeviceService>,
        permissions: Arc<dyn GemNotificationPermissions>,
    ) -> Self {
        Self {
            api,
            preferences,
            store,
            assets,
            device,
            permissions,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.preferences.is_price_alerts_enabled()
    }

    pub async fn set_enabled(&self, enabled: bool) -> Result<(), GemServiceError> {
        match enabled {
            true => self.enable().await.map(|_| ()),
            false if self.is_enabled() => self.device.set_price_alerts_enabled(false).await,
            false => Ok(()),
        }
    }

    pub fn new_alert_session(&self, asset_id: AssetId, format: GemNumberFormat) -> GemPriceAlertSession {
        GemPriceAlertSession::new(asset_id, self.get_currency(), format)
    }

    pub fn get_currency(&self) -> Currency {
        self.preferences.get_currency()
    }

    pub async fn enable_price_alert(&self, alert: PriceAlert) -> Result<bool, GemServiceError> {
        if !self.enable().await? {
            return Ok(false);
        }
        self.add_price_alerts(vec![alert]).await?;
        Ok(true)
    }

    pub async fn set_auto_alert(&self, asset: Asset, enabled: bool) -> Result<Option<GemToast>, GemServiceError> {
        let alert = PriceAlert::new_auto(asset.id, self.get_currency());
        let changed = match enabled {
            true => self.enable_price_alert(alert).await?,
            false => {
                self.delete_price_alerts(vec![alert]).await?;
                true
            }
        };
        Ok(changed.then(|| GemToast::price_alerts(asset.name, enabled)))
    }

    pub async fn refresh(&self, asset_id: Option<AssetId>) -> GemLoadState {
        GemLoadState::of(&self.sync(asset_id).await)
    }

    pub async fn delete_price_alerts(&self, alerts: Vec<PriceAlert>) -> Result<(), GemServiceError> {
        self.store.update_price_alerts(Vec::new(), alerts.iter().map(PriceAlert::id).collect()).await?;
        match self.api.client.delete_price_alerts(alerts.clone()).await {
            Ok(()) => Ok(()),
            Err(error) => {
                self.store.update_price_alerts(alerts, Vec::new()).await?;
                Err(GemApiError::from(error).into())
            }
        }
    }
}

#[uniffi::export]
pub fn price_alerts_toggle_row(enabled: bool) -> GemListRow {
    GemListRow::toggle(GemListRowTitle::EnablePriceAlerts, GemListRowIcon::None, enabled, GemRowAction::PriceAlerts)
}

impl GemPriceAlertService {
    pub fn is_available(&self) -> bool {
        self.permissions.is_available()
    }

    async fn enable(&self) -> Result<bool, GemServiceError> {
        if !request_notification_permission(self.permissions.as_ref(), &self.preferences).await? {
            return Ok(false);
        }
        self.device.set_price_alerts_enabled(true).await?;
        Ok(true)
    }

    pub async fn price_alerts(&self, asset_id: Option<AssetId>) -> Result<Vec<PriceAlert>, GemServiceError> {
        self.store.get_price_alerts(asset_id).await
    }

    pub async fn sync(&self, asset_id: Option<AssetId>) -> Result<(), GemServiceError> {
        let remote = self.api.client.get_price_alerts(asset_id.as_ref().map(ToString::to_string)).await.map_err(GemApiError::from)?;
        let remote = match &asset_id {
            Some(asset_id) => remote.into_iter().filter(|alert| alert.asset_id == *asset_id).collect(),
            None => remote,
        };
        let local = self.store.get_price_alerts(asset_id).await?;
        let changes = rules::reconcile(local, remote);
        if changes.delete_ids.is_empty() && changes.alerts.is_empty() {
            return Ok(());
        }
        self.assets.sync_missing_assets(changes.alerts.iter().map(|alert| alert.asset_id.clone()).collect()).await?;
        self.store.update_price_alerts(changes.alerts, changes.delete_ids).await
    }

    pub async fn add_price_alerts(&self, alerts: Vec<PriceAlert>) -> Result<(), GemServiceError> {
        self.store.update_price_alerts(alerts.clone(), Vec::new()).await?;
        match self.api.client.add_price_alerts(alerts.clone()).await {
            Ok(()) => Ok(()),
            Err(error) => {
                self.store.update_price_alerts(Vec::new(), alerts.iter().map(PriceAlert::id).collect()).await?;
                Err(GemApiError::from(error).into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::rules::reconcile;
    use super::testkit::PriceAlertTestkit;
    use crate::services::banner::testkit::MemoryNotificationPermissions;
    use crate::services::device::testkit::registering_device_provider;
    use crate::services::error::GemServiceError;
    use crate::services::preferences::rules::GemNotificationPrompt;
    use crate::services::price_alert::store::GemPriceAlertStore;
    use crate::testkit::TestAlienProvider;
    use futures::executor::block_on;
    use primitives::{Asset, AssetId, Chain, PriceAlert};
    use std::sync::Arc;

    #[test]
    fn test_turning_alerts_on_or_off_reaches_the_device_record_at_once() {
        let kit = PriceAlertTestkit::with_provider(Arc::new(TestAlienProvider::offline()), Arc::new(MemoryNotificationPermissions::granted()));
        assert_eq!(block_on(kit.service.set_enabled(true)), Err(GemServiceError::Offline));
        assert!(kit.service.is_enabled(), "the choice is kept for the next sync");
        let enabled_paths = kit.provider.requested_paths();
        assert!(enabled_paths.iter().any(|path| path.contains("devices")), "{enabled_paths:?}");

        assert_eq!(block_on(kit.service.set_enabled(false)), Err(GemServiceError::Offline));
        assert!(!kit.service.is_enabled());
        assert!(kit.provider.requested_paths().len() > enabled_paths.len(), "turning alerts off is sent too, not left for the next app open");

        let denied = PriceAlertTestkit::with_provider(Arc::new(TestAlienProvider::offline()), Arc::new(MemoryNotificationPermissions::default()));
        assert_eq!(block_on(denied.service.set_enabled(true)), Ok(()));
        assert!(!denied.service.is_enabled());
        assert!(denied.provider.requested_paths().is_empty());
    }

    #[test]
    fn test_an_alert_is_enabled_only_after_notifications_are_allowed() {
        let asset = Asset::from_chain(Chain::Bitcoin);

        let denied = PriceAlertTestkit::with_provider(Arc::new(TestAlienProvider::with_json(200, "{}")), Arc::new(MemoryNotificationPermissions::default()));
        assert_eq!(block_on(denied.service.set_auto_alert(asset.clone(), true)), Ok(None));
        assert!(denied.store.identifiers().is_empty(), "a refused permission keeps no alert");
        assert!(denied.provider.requested_paths().is_empty());
        assert_eq!(
            denied.service.preferences.notification_prompt(false),
            GemNotificationPrompt::OpenSettings,
            "the refusal is remembered, so the next tap opens Settings"
        );

        let granted = PriceAlertTestkit::with_provider(Arc::new(registering_device_provider()), Arc::new(MemoryNotificationPermissions::granted()));
        assert!(block_on(granted.service.set_auto_alert(asset, true)).unwrap().is_some());
        assert!(granted.service.is_enabled());
        assert_eq!(granted.store.identifiers().len(), 1);
    }

    #[test]
    fn test_an_alert_asks_for_notifications_even_when_price_alerts_are_already_on() {
        let asset = Asset::from_chain(Chain::Bitcoin);
        let push_off = |permissions| {
            let kit = PriceAlertTestkit::with_provider(Arc::new(registering_device_provider()), permissions);
            kit.service.preferences.set_price_alerts_enabled(true).unwrap();
            kit.service.preferences.set_push_notifications_enabled(false).unwrap();
            kit
        };

        let denied = push_off(Arc::new(MemoryNotificationPermissions::default()));
        assert_eq!(block_on(denied.service.set_auto_alert(asset.clone(), true)), Ok(None));
        assert!(denied.store.identifiers().is_empty(), "an alert that can never be delivered is not kept");
        assert!(denied.provider.requested_paths().is_empty());

        let granted = push_off(Arc::new(MemoryNotificationPermissions::granted()));
        assert!(block_on(granted.service.set_auto_alert(asset, true)).unwrap().is_some());
        assert!(granted.service.preferences.is_push_notifications_enabled(), "push is turned back on with the alert");
        assert_eq!(granted.store.identifiers().len(), 1);
    }

    #[test]
    fn test_an_alert_the_api_refused_is_not_left_behind_for_the_next_reconciliation() {
        let alert = PriceAlert::mock(Chain::Bitcoin, Some(1.0));

        let added = PriceAlertTestkit::with_provider(Arc::new(TestAlienProvider::offline()), Arc::new(MemoryNotificationPermissions::granted()));
        assert_eq!(block_on(added.service.add_price_alerts(vec![alert.clone()])), Err(GemServiceError::Offline));
        assert!(added.store.identifiers().is_empty());

        let deleted = PriceAlertTestkit::with_provider(Arc::new(TestAlienProvider::offline()), Arc::new(MemoryNotificationPermissions::granted()));
        block_on(deleted.store.update_price_alerts(vec![alert.clone()], Vec::new())).unwrap();
        assert_eq!(block_on(deleted.service.delete_price_alerts(vec![alert.clone()])), Err(GemServiceError::Offline));
        assert_eq!(deleted.store.identifiers(), vec![alert.id()]);
    }

    #[test]
    fn test_a_store_that_cannot_write_never_reaches_the_api() {
        let kit = PriceAlertTestkit::with_provider(Arc::new(TestAlienProvider::offline()), Arc::new(MemoryNotificationPermissions::granted()));
        let error = GemServiceError::Store { msg: "disk full".to_string() };
        *kit.store.write_error.lock().unwrap() = Some(error.clone());

        assert_eq!(block_on(kit.service.add_price_alerts(vec![PriceAlert::mock(Chain::Bitcoin, Some(1.0))])), Err(error));
        assert!(kit.provider.requested_paths().is_empty());
    }

    #[test]
    fn test_synced_alerts_are_kept_and_the_assets_they_name_are_stored() {
        let bitcoin = PriceAlert::mock(Chain::Bitcoin, Some(1.0));
        let unknown = PriceAlert {
            asset_id: AssetId::from_token(Chain::Ethereum, "0xunknown"),
            ..PriceAlert::mock(Chain::Ethereum, Some(2.0))
        };
        let alerts = serde_json::to_string(&vec![bitcoin.clone(), unknown.clone()]).unwrap();
        let assets = serde_json::to_string(&vec![Asset::from_chain(Chain::Bitcoin).as_basic_primitive()]).unwrap();
        let provider = TestAlienProvider::with_json_by_path(200, &[("price-alerts", &alerts), ("/v1/assets", &assets)]);
        let kit = PriceAlertTestkit::with_provider(Arc::new(provider), Arc::new(MemoryNotificationPermissions::granted()));

        block_on(kit.service.sync(None)).unwrap();

        assert_eq!(kit.store.identifiers(), vec![bitcoin.id(), unknown.id()], "an alert whose asset the API does not know is still kept");
        let stored: Vec<AssetId> = kit.asset_store.assets.lock().unwrap().iter().map(|basic| basic.asset.id.clone()).collect();
        assert_eq!(stored, vec![bitcoin.asset_id]);
    }

    #[test]
    fn test_reconcile() {
        let local = vec![PriceAlert::mock(Chain::Bitcoin, None), PriceAlert::mock(Chain::Ethereum, None)];
        let remote = vec![PriceAlert::mock(Chain::Bitcoin, None), PriceAlert::mock(Chain::Solana, Some(1.0))];
        let changes = reconcile(local.clone(), remote.clone());
        assert_eq!(changes.delete_ids, vec![local[1].id()]);
        assert_eq!(changes.alerts.iter().map(PriceAlert::id).collect::<Vec<_>>(), vec![remote[1].id()]);

        let unchanged = reconcile(local.clone(), local);
        assert!(unchanged.delete_ids.is_empty() && unchanged.alerts.is_empty());

        let changes = reconcile(Vec::new(), Vec::new());
        assert!(changes.delete_ids.is_empty() && changes.alerts.is_empty());
    }
}
