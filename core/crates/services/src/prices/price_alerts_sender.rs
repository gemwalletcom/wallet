use std::sync::Arc;

use crate::ConfigCacher;
use crate::prices::{PriceAlertClient, PriceAlertMetrics};
use config_keys::ConfigKey;
use prices::PriceAlertRules;
use streamer::{NotificationsPayload, StreamProducerQueue};

pub struct PriceAlertSender {
    config: Arc<ConfigCacher>,
    price_alert_client: PriceAlertClient,
    stream_producer: Arc<dyn StreamProducerQueue>,
    metrics: Arc<dyn PriceAlertMetrics>,
}

impl PriceAlertSender {
    pub fn new(config: Arc<ConfigCacher>, price_alert_client: PriceAlertClient, stream_producer: Arc<dyn StreamProducerQueue>, metrics: Arc<dyn PriceAlertMetrics>) -> Self {
        Self {
            config,
            price_alert_client,
            stream_producer,
            metrics,
        }
    }

    pub async fn run_observer(&self) -> Result<usize, Box<dyn std::error::Error + Send + Sync>> {
        let notification_cooldown = self.config.get_duration(ConfigKey::AlerterPriceAlertsCooldown).await?;
        let price_change_threshold = self.config.get_f64(ConfigKey::AlerterPriceAlertsThreshold).await?;
        let rank_divisor = self.config.get_f64(ConfigKey::AlerterPriceAlertsRankDivisor).await?;
        let milestones = self.config.get_json::<Vec<f64>>(ConfigKey::AlerterPriceAlertsMilestones).await?;
        let primary_price_max_age = self.config.get_duration(ConfigKey::PricePrimaryMaxAge).await?;

        let rules = PriceAlertRules {
            notification_cooldown,
            price_change_threshold,
            rank_divisor,
            milestones,
        };

        let price_alert_notifications = self.price_alert_client.get_devices_to_alert(rules, primary_price_max_age).await?;
        let notifications = self.price_alert_client.get_notifications_for_price_alerts(price_alert_notifications);
        self.stream_producer.publish_notifications_price_alerts(NotificationsPayload::new(notifications.clone())).await?;
        let alerts = self.price_alert_client.get_price_alerts_counts().await?;
        let devices = self.price_alert_client.get_price_alerts_devices_count().await?;
        self.metrics.record_price_alerts(alerts, devices);
        Ok(notifications.len())
    }
}
