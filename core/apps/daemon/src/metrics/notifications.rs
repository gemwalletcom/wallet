use metrics::{Counter, Family, LabelEncoder, LabelSet, MetricsRegistry};
use primitives::{Chain, Platform};
use push_notification::{GorushNotification, PushNotificationTypes};
use services::notifications::{PushMetrics, PushStatus};
use strum::IntoEnumIterator;

use super::MetricsProvider;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct PushLabels {
    notification_type: PushNotificationTypes,
    chain: Option<Chain>,
    platform: Option<Platform>,
    status: PushStatus,
}

impl LabelSet for PushLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("type", self.notification_type.as_ref());
        encoder.add("chain", self.chain.as_ref().map_or("", AsRef::as_ref));
        encoder.add("platform", self.platform.as_ref().map_or("", AsRef::as_ref));
        encoder.add("status", self.status.as_ref());
        encoder.add("reason", self.status.reason().map_or("", Into::into));
    }
}

#[derive(Default)]
pub struct NotificationMetrics {
    pushes: Family<PushLabels, Counter>,
}

impl PushMetrics for NotificationMetrics {
    fn record_push(&self, notification: &GorushNotification, status: PushStatus) {
        let labels = PushLabels {
            notification_type: notification.data.notification_type,
            chain: notification.chain,
            platform: Platform::iter().find(|platform| platform.as_i32() == notification.platform),
            status,
        };
        self.pushes.get_or_create(&labels).inc();
    }
}

impl MetricsProvider for NotificationMetrics {
    fn register(&self, registry: &mut MetricsRegistry) {
        registry.register("push_notifications", "Push notifications sent through Gorush", self.pushes.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{Device, WalletId};
    use push_notification::PushNotification;
    use services::notifications::PushErrorReason;

    #[test]
    fn test_register_encodes_push_notifications() {
        let metrics = NotificationMetrics::default();
        let data = PushNotification::new_stake(WalletId::Multicoin("0x1".to_string()), Chain::Ethereum.as_asset_id());
        let stake = GorushNotification::from_device(Device::mock(), String::new(), String::new(), data).unwrap().with_chain(Chain::Ethereum);
        let test = GorushNotification::for_token_validation("token".to_string(), Device::mock().platform.as_i32());

        metrics.record_push(&stake, PushStatus::Success);
        metrics.record_push(&stake, PushStatus::Success);
        metrics.record_push(&stake, PushStatus::Error(PushErrorReason::InvalidDevice));
        metrics.record_push(&test, PushStatus::Success);

        let mut registry = MetricsRegistry::new();
        metrics.register(&mut registry);
        let output = registry.encode();

        assert!(output.contains(r#"push_notifications_total{type="stake",chain="ethereum",platform="ios",status="success",reason=""} 2"#));
        assert!(output.contains(r#"push_notifications_total{type="stake",chain="ethereum",platform="ios",status="error",reason="invalid_device"} 1"#));
        assert!(output.contains(r#"push_notifications_total{type="test",chain="",platform="ios",status="success",reason=""} 1"#));
    }
}
