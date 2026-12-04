use std::str::FromStr;
pub mod rules;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;

use crate::services::error::GemServiceError;
use std::sync::{Arc, Mutex};

use primitives::ChartPeriod;

use crate::services::chart::GemChartStyle;
use primitives::currency::Currency;
use primitives::{Appearance, AssetId, Chain, ConfigResponse, Device, PerpetualMarginType, WalletType};

use crate::config::perpetual_config;
use crate::services::assets::AssetList;
use primitives::unix_seconds;

pub use store::{GemPreferencesStore, GemSecureStore};

const PRICE_ALERTS_ENABLED: &str = "price_alerts_enabled";
const CURRENCY: &str = "currency";
const CHART_PERIOD: &str = "chart_period";
const CHART_STYLE_CANDLES: &str = "chart_style_candles";
const PERPETUAL_CHART_PERIOD: &str = "perpetual_chart_period";
const PUSH_NOTIFICATIONS_ENABLED: &str = "is_push_notifications_enabled";
const LAUNCHES_COUNT: &str = "launches_count";
const RATE_APPLICATION_SHOWN: &str = "rate_application_shown";
const NOTIFICATIONS_ASKED_AT: &str = "notifications_asked_at";
const PUSH_NOTIFICATIONS_DECLINED: &str = "push_notifications_declined";
const SKIPPED_APP_VERSION: &str = "skipped_app_version";
const CONFIG: &str = "config";
const BUY_ASSETS_VERSION: &str = "buy_assets_version";
const SELL_ASSETS_VERSION: &str = "sell_assets_version";
const SWAP_ASSETS_VERSION: &str = "swap_assets_version";
const ASSET_UPDATED_AT: &str = "asset_updated_at";
const EXPLORER_NAME: &str = "explorer_name";
const PERPETUAL_MARKETS_UPDATED_AT: &str = "perpetual_markets_updated_at";
const PERPETUAL_PRICES_UPDATED_AT: &str = "perpetual_prices_updated_at";
const SWAP_SLIPPAGE_BPS: &str = "swap_slippage_bps";
const PERPETUAL_LEVERAGE: &str = "perpetual_leverage";
const PERPETUAL_MARGIN_TYPE: &str = "perpetual_margin_type";
const PERPETUAL_TAKE_PROFIT: &str = "perpetual_take_profit";
const PERPETUAL_STOP_LOSS: &str = "perpetual_stop_loss";
const IS_PERPETUAL_ENABLED: &str = "is_perpetual_enabled";
const IS_HIDE_BALANCE_ENABLED: &str = "is_hide_balance_enabled";
const IS_DEVELOPER_ENABLED: &str = "is_developer_enabled";
const IS_ACCEPT_TERMS_COMPLETED: &str = "is_accept_terms_completed";
const IS_AUTHENTICATION_OFFERED: &str = "is_authentication_offered";
const APPEARANCE: &str = "appearance";
const IS_DEVICE_REGISTERED: &str = "is_device_registered";
const SUBSCRIPTIONS_VERSION: &str = "subscriptions_version";
const PUSHED_DEVICE: &str = "pushed_device";

#[uniffi::export(rust, foreign)]
pub trait GemPreferencesObserver: Send + Sync {
    fn on_preferences_changed(&self);
}

#[derive(uniffi::Object)]
pub struct GemPreferencesService {
    store: Arc<dyn GemPreferencesStore>,
    observer: Mutex<Option<Arc<dyn GemPreferencesObserver>>>,
}

#[uniffi::export]
impl GemPreferencesService {
    pub fn get_currency(&self) -> Currency {
        self.stored_currency().unwrap_or(Currency::USD)
    }

    pub fn set_currency(&self, currency: Currency) -> Result<(), GemServiceError> {
        self.set_observed(CURRENCY, currency.as_ref().to_string())
    }

    pub fn setup_currency(&self, locale_currency: Option<String>) -> Result<Currency, GemServiceError> {
        if let Some(currency) = self.stored_currency() {
            return Ok(currency);
        }
        let currency = rules::default_currency(locale_currency);
        self.set_currency(currency.clone())?;
        Ok(currency)
    }

    pub fn is_push_notifications_enabled(&self) -> bool {
        self.store.get(PUSH_NOTIFICATIONS_ENABLED.to_string()).as_deref() == Some("true")
    }

    pub fn is_perpetual_enabled(&self) -> bool {
        rules::flag(self.store.get(IS_PERPETUAL_ENABLED.to_string()))
    }

    pub fn set_perpetual_enabled(&self, enabled: bool) -> Result<(), GemServiceError> {
        self.set_observed(IS_PERPETUAL_ENABLED, enabled.to_string())
    }

    pub fn is_hide_balance_enabled(&self) -> bool {
        rules::flag(self.store.get(IS_HIDE_BALANCE_ENABLED.to_string()))
    }

    pub fn set_hide_balance_enabled(&self, enabled: bool) -> Result<(), GemServiceError> {
        self.set_observed(IS_HIDE_BALANCE_ENABLED, enabled.to_string())
    }

    pub fn is_developer_enabled(&self) -> bool {
        rules::flag(self.store.get(IS_DEVELOPER_ENABLED.to_string()))
    }

    pub fn set_developer_enabled(&self, enabled: bool) -> Result<(), GemServiceError> {
        self.set_observed(IS_DEVELOPER_ENABLED, enabled.to_string())
    }

    pub fn is_accept_terms_completed(&self) -> bool {
        rules::flag(self.store.get(IS_ACCEPT_TERMS_COMPLETED.to_string()))
    }

    pub fn set_accept_terms_completed(&self) -> Result<(), GemServiceError> {
        self.set_observed(IS_ACCEPT_TERMS_COMPLETED, true.to_string())
    }

    pub fn should_offer_authentication(&self, is_available: bool, is_enabled: bool) -> bool {
        rules::should_offer_authentication(is_available, is_enabled, rules::flag(self.store.get(IS_AUTHENTICATION_OFFERED.to_string())))
    }

    pub fn set_authentication_offered(&self) -> Result<(), GemServiceError> {
        self.store.set(IS_AUTHENTICATION_OFFERED.to_string(), true.to_string())
    }

    pub fn get_appearance(&self) -> Appearance {
        rules::appearance(self.store.get(APPEARANCE.to_string()))
    }

    pub fn set_appearance(&self, appearance: Appearance) -> Result<(), GemServiceError> {
        self.set_observed(APPEARANCE, rules::appearance_value(appearance).to_string())
    }

    pub fn increment_launches_count(&self) -> Result<u32, GemServiceError> {
        let count = self.get_launches_count() + 1;
        self.store.set(LAUNCHES_COUNT.to_string(), count.to_string())?;
        Ok(count)
    }

    pub fn should_request_review(&self) -> bool {
        let shown = self.store.get(RATE_APPLICATION_SHOWN.to_string()).as_deref() == Some("true");
        rules::should_request_review(self.get_launches_count(), shown)
    }

    pub fn set_rate_application_shown(&self) -> Result<(), GemServiceError> {
        self.store.set(RATE_APPLICATION_SHOWN.to_string(), "true".to_string())
    }

    pub fn notification_prompt(&self, is_granted: bool) -> rules::GemNotificationPrompt {
        rules::notification_prompt(is_granted, self.notifications_asked_at().is_some())
    }

    #[uniffi::constructor]
    pub fn new(store: Arc<dyn GemPreferencesStore>) -> Self {
        Self { store, observer: Mutex::new(None) }
    }

    pub fn set_observer(&self, observer: Arc<dyn GemPreferencesObserver>) {
        *self.observer.lock().unwrap() = Some(observer);
    }
}

impl GemPreferencesService {
    pub fn set_push_notifications_enabled(&self, enabled: bool) -> Result<(), GemServiceError> {
        self.store.set(PUSH_NOTIFICATIONS_ENABLED.to_string(), enabled.to_string())
    }

    pub fn should_ask_notifications(&self) -> bool {
        let last_asked_at = self.notifications_asked_at().unwrap_or(0);
        rules::should_ask_notifications(self.is_push_notifications_declined(), last_asked_at, unix_seconds().unwrap_or(last_asked_at))
    }

    fn notifications_asked_at(&self) -> Option<u64> {
        self.store.get(NOTIFICATIONS_ASKED_AT.to_string()).and_then(|value| value.parse().ok())
    }

    pub fn set_notifications_asked(&self) -> Result<(), GemServiceError> {
        let now = unix_seconds().map_err(GemServiceError::core)?;
        self.store.set(NOTIFICATIONS_ASKED_AT.to_string(), now.to_string())
    }

    pub fn show_perpetuals(&self, wallet_type: WalletType, chains: Vec<Chain>) -> bool {
        crate::services::perpetual::rules::show_perpetuals(self.is_perpetual_enabled(), wallet_type, &chains)
    }

    pub fn get_chart_period(&self) -> ChartPeriod {
        self.store.get(CHART_PERIOD.to_string()).and_then(|value| ChartPeriod::from_str(&value).ok()).unwrap_or(ChartPeriod::Day)
    }

    pub fn set_chart_period(&self, period: ChartPeriod) -> Result<(), GemServiceError> {
        self.store.set(CHART_PERIOD.to_string(), period.as_ref().to_string())
    }

    pub fn get_chart_style(&self) -> GemChartStyle {
        match self.store.get(CHART_STYLE_CANDLES.to_string()).as_deref() {
            Some("true") => GemChartStyle::Candles,
            _ => GemChartStyle::Line,
        }
    }

    pub fn set_chart_style(&self, style: GemChartStyle) -> Result<(), GemServiceError> {
        self.store.set(CHART_STYLE_CANDLES.to_string(), (style == GemChartStyle::Candles).to_string())
    }

    pub fn clear(&self) -> Result<(), GemServiceError> {
        self.store.clear()?;
        self.notify();
        Ok(())
    }

    pub fn show_collections(&self, wallet_type: WalletType, chains: Vec<Chain>) -> bool {
        crate::services::wallet::rules::show_collections(wallet_type, &chains)
    }

    pub fn get_perpetual_leverage(&self) -> u8 {
        rules::percent_or_default(self.store.get(PERPETUAL_LEVERAGE.to_string()), perpetual_config::DEFAULT_LEVERAGE)
    }

    pub fn set_perpetual_leverage(&self, leverage: u8) -> Result<(), GemServiceError> {
        self.set_observed(PERPETUAL_LEVERAGE, leverage.to_string())
    }

    pub fn get_perpetual_margin_type(&self) -> PerpetualMarginType {
        self.store.get(PERPETUAL_MARGIN_TYPE.to_string()).and_then(|value| value.parse().ok()).unwrap_or(PerpetualMarginType::Isolated)
    }

    pub fn set_perpetual_margin_type(&self, margin_type: PerpetualMarginType) -> Result<(), GemServiceError> {
        self.set_observed(PERPETUAL_MARGIN_TYPE, margin_type.as_ref().to_string())
    }

    pub fn get_perpetual_take_profit_percent(&self) -> u8 {
        rules::percent_or_default(self.store.get(PERPETUAL_TAKE_PROFIT.to_string()), perpetual_config::DEFAULT_TAKE_PROFIT_PERCENT)
    }

    pub fn set_perpetual_take_profit_percent(&self, percent: u8) -> Result<(), GemServiceError> {
        self.set_observed(PERPETUAL_TAKE_PROFIT, percent.to_string())
    }

    pub fn get_perpetual_stop_loss_percent(&self) -> u8 {
        rules::percent_or_default(self.store.get(PERPETUAL_STOP_LOSS.to_string()), perpetual_config::DEFAULT_STOP_LOSS_PERCENT)
    }

    pub fn set_perpetual_stop_loss_percent(&self, percent: u8) -> Result<(), GemServiceError> {
        self.set_observed(PERPETUAL_STOP_LOSS, percent.to_string())
    }

    pub fn get_swap_slippage_bps(&self) -> Option<u32> {
        rules::swap_slippage_bps(self.store.get(SWAP_SLIPPAGE_BPS.to_string()))
    }

    pub fn set_swap_slippage_bps(&self, bps: Option<u32>) -> Result<(), GemServiceError> {
        match bps.filter(|bps| *bps > 0) {
            Some(bps) => self.store.set(SWAP_SLIPPAGE_BPS.to_string(), bps.to_string()),
            None => self.store.remove(SWAP_SLIPPAGE_BPS.to_string()),
        }
    }

    pub fn get_perpetual_chart_period(&self) -> ChartPeriod {
        self.store.get(PERPETUAL_CHART_PERIOD.to_string()).and_then(|value| ChartPeriod::from_str(&value).ok()).unwrap_or(ChartPeriod::Day)
    }
    pub fn set_perpetual_chart_period(&self, period: ChartPeriod) -> Result<(), GemServiceError> {
        self.store.set(PERPETUAL_CHART_PERIOD.to_string(), period.as_ref().to_string())
    }
    fn is_push_notifications_declined(&self) -> bool {
        self.store.get(PUSH_NOTIFICATIONS_DECLINED.to_string()).as_deref() == Some("true")
    }
    pub fn set_push_notifications_declined(&self, declined: bool) -> Result<(), GemServiceError> {
        self.store.set(PUSH_NOTIFICATIONS_DECLINED.to_string(), declined.to_string())
    }
    fn get_launches_count(&self) -> u32 {
        self.store.get(LAUNCHES_COUNT.to_string()).and_then(|value| value.parse().ok()).unwrap_or(0)
    }
    pub fn is_price_alerts_enabled(&self) -> bool {
        self.store.get(PRICE_ALERTS_ENABLED.to_string()).as_deref() == Some("true")
    }

    pub fn set_price_alerts_enabled(&self, enabled: bool) -> Result<(), GemServiceError> {
        self.store.set(PRICE_ALERTS_ENABLED.to_string(), enabled.to_string())
    }
}

impl GemPreferencesService {
    pub fn get_skipped_app_version(&self) -> Option<String> {
        self.store.get(SKIPPED_APP_VERSION.to_string())
    }

    pub fn set_skipped_app_version(&self, version: String) -> Result<(), GemServiceError> {
        self.store.set(SKIPPED_APP_VERSION.to_string(), version)
    }

    pub fn get_perpetual_markets_updated_at(&self) -> Option<i64> {
        self.get_timestamp(PERPETUAL_MARKETS_UPDATED_AT)
    }

    pub fn set_perpetual_markets_updated_at(&self, timestamp: Option<i64>) -> Result<(), GemServiceError> {
        self.set_timestamp(PERPETUAL_MARKETS_UPDATED_AT, timestamp)
    }

    pub fn get_perpetual_prices_updated_at(&self) -> Option<i64> {
        self.get_timestamp(PERPETUAL_PRICES_UPDATED_AT)
    }

    pub fn set_perpetual_prices_updated_at(&self, timestamp: Option<i64>) -> Result<(), GemServiceError> {
        self.set_timestamp(PERPETUAL_PRICES_UPDATED_AT, timestamp)
    }

    fn get_timestamp(&self, key: &str) -> Option<i64> {
        crate::services::clock::parse_timestamp(self.store.get(key.to_string()))
    }

    fn set_timestamp(&self, key: &str, timestamp: Option<i64>) -> Result<(), GemServiceError> {
        match timestamp {
            Some(timestamp) => self.store.set(key.to_string(), timestamp.to_string()),
            None => self.store.remove(key.to_string()),
        }
    }

    pub fn get_assets_version(&self, list: AssetList) -> Option<String> {
        self.store.get(assets_version_key(list).to_string())
    }

    pub fn set_assets_version(&self, list: AssetList, version: String) -> Result<(), GemServiceError> {
        self.store.set(assets_version_key(list).to_string(), version)
    }

    pub fn remove_assets_version(&self, list: AssetList) -> Result<(), GemServiceError> {
        self.store.remove(assets_version_key(list).to_string())
    }

    pub fn get_config(&self) -> Option<ConfigResponse> {
        self.store.get(CONFIG.to_string()).and_then(|json| serde_json::from_str(&json).ok())
    }

    pub fn get_asset_updated_at(&self, asset_id: &AssetId) -> Option<i64> {
        self.get_timestamp(&asset_updated_at_key(asset_id))
    }

    pub fn set_asset_updated_at(&self, asset_id: &AssetId, timestamp: i64) -> Result<(), GemServiceError> {
        self.set_timestamp(&asset_updated_at_key(asset_id), Some(timestamp))
    }

    pub fn get_explorer_name(&self, chain: Chain) -> Option<String> {
        self.store.get(explorer_name_key(chain))
    }

    pub fn set_explorer_name(&self, chain: Chain, name: String) -> Result<(), GemServiceError> {
        self.store.set(explorer_name_key(chain), name)
    }

    pub fn set_config(&self, config: &ConfigResponse) -> Result<(), GemServiceError> {
        let json = serde_json::to_string(config).map_err(|error| GemServiceError::Store { msg: error.to_string() })?;
        self.store.set(CONFIG.to_string(), json)
    }
}

fn explorer_name_key(chain: Chain) -> String {
    format!("{EXPLORER_NAME}_{}", chain.as_ref())
}

fn asset_updated_at_key(asset_id: &AssetId) -> String {
    format!("{ASSET_UPDATED_AT}_{asset_id}")
}

fn assets_version_key(list: AssetList) -> &'static str {
    match list {
        AssetList::Buy => BUY_ASSETS_VERSION,
        AssetList::Sell => SELL_ASSETS_VERSION,
        AssetList::Swap => SWAP_ASSETS_VERSION,
    }
}

impl GemPreferencesService {
    fn stored_currency(&self) -> Option<Currency> {
        self.store.get(CURRENCY.to_string()).and_then(|code| Currency::from_str(&code).ok())
    }

    fn set_observed(&self, key: &str, value: String) -> Result<(), GemServiceError> {
        self.store.set(key.to_string(), value)?;
        self.notify();
        Ok(())
    }

    fn notify(&self) {
        let observer = self.observer.lock().unwrap().clone();
        if let Some(observer) = observer {
            observer.on_preferences_changed();
        }
    }
}

impl GemPreferencesService {
    pub fn is_device_registered(&self) -> bool {
        rules::flag(self.store.get(IS_DEVICE_REGISTERED.to_string()))
    }

    pub fn set_device_registered(&self, registered: bool) -> Result<(), GemServiceError> {
        self.store.set(IS_DEVICE_REGISTERED.to_string(), registered.to_string())
    }

    pub fn get_subscriptions_version(&self) -> i32 {
        self.store.get(SUBSCRIPTIONS_VERSION.to_string()).and_then(|value| value.parse().ok()).unwrap_or(0)
    }

    pub fn set_subscriptions_version(&self, version: i32) -> Result<(), GemServiceError> {
        self.store.set(SUBSCRIPTIONS_VERSION.to_string(), version.to_string())
    }

    pub fn get_pushed_device(&self) -> Option<Device> {
        self.store.get(PUSHED_DEVICE.to_string()).and_then(|json| serde_json::from_str(&json).ok())
    }

    pub fn set_pushed_device(&self, device: &Device) -> Result<(), GemServiceError> {
        let json = serde_json::to_string(device).map_err(GemServiceError::core)?;
        self.store.set(PUSHED_DEVICE.to_string(), json)
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::MemoryPreferencesStore;
    use super::*;

    #[derive(Default)]
    struct CountingObserver(std::sync::atomic::AtomicUsize);

    impl GemPreferencesObserver for CountingObserver {
        fn on_preferences_changed(&self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn test_the_observer_hears_the_preferences_screens_show_and_not_bookkeeping() {
        let service = GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default()));
        let observer = Arc::new(CountingObserver::default());
        service.set_observer(observer.clone());
        let count = || observer.0.load(std::sync::atomic::Ordering::SeqCst);

        service.set_currency(Currency::EUR).unwrap();
        service.set_developer_enabled(true).unwrap();
        service.set_perpetual_enabled(true).unwrap();
        assert_eq!(count(), 3);

        service.set_price_alerts_enabled(true).unwrap();
        service.set_device_registered(true).unwrap();
        assert_eq!(count(), 3, "internal bookkeeping does not redraw the apps");

        service.clear().unwrap();
        assert_eq!(count(), 4);
    }

    #[test]
    fn test_a_shown_prompt_opens_settings_even_after_the_re_ask_wait() {
        let service = GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default()));

        assert_eq!(service.notification_prompt(false), rules::GemNotificationPrompt::Request);

        service.set_notifications_asked_days_ago(31);

        assert!(service.should_ask_notifications());
        assert_eq!(service.notification_prompt(false), rules::GemNotificationPrompt::OpenSettings, "the system shows its prompt once");
    }

    #[test]
    fn test_price_alerts_enabled_defaults_to_false_and_round_trips() {
        let service = GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default()));

        assert!(!service.is_price_alerts_enabled());

        service.set_price_alerts_enabled(true).unwrap();
        assert!(service.is_price_alerts_enabled());

        service.set_price_alerts_enabled(false).unwrap();
        assert!(!service.is_price_alerts_enabled());
    }

    #[test]
    fn test_clear_removes_stored_preferences() {
        let service = GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default()));
        service.set_developer_enabled(true).unwrap();
        service.set_accept_terms_completed().unwrap();

        service.clear().unwrap();

        assert!(!service.is_developer_enabled());
        assert!(!service.is_accept_terms_completed());
    }

    #[test]
    fn test_should_offer_authentication() {
        let service = GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default()));
        assert!(service.should_offer_authentication(true, false));

        service.set_authentication_offered().unwrap();
        assert!(!service.should_offer_authentication(true, false));
    }
}
