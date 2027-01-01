use crate::{Device, DeviceLocale, Platform, PlatformStore, currency::Currency};

impl Device {
    pub fn mock() -> Self {
        Self {
            id: "test-device-id".to_string(),
            platform: Platform::IOS,
            platform_store: PlatformStore::AppStore,
            os: "iOS 17.0".to_string(),
            model: "iPhone 15".to_string(),
            token: "test-token-123".to_string(),
            locale: DeviceLocale::EN,
            version: "1.0.0".to_string(),
            currency: Currency::USD,
            is_push_enabled: true,
            is_price_alerts_enabled: Some(true),
            subscriptions_version: 1,
        }
    }

    pub fn mock_with_id(id: &str) -> Self {
        Self { id: id.to_string(), ..Self::mock() }
    }

    pub fn mock_with(is_push_enabled: bool, token: String, is_price_alerts_enabled: Option<bool>) -> Self {
        Self {
            is_push_enabled,
            token,
            is_price_alerts_enabled,
            ..Self::mock()
        }
    }
}
