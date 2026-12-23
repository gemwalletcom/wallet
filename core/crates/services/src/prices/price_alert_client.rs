use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use gem_tracing::info_with_fields;
use localizer::LanguageLocalizer;
use number_formatter::NumberFormatter;
use prices::{PriceAlertNotification, PriceAlertRules};
use primitives::{AssetId, Chain, DateTime, PriceAlert, PriceAlertNotificationType, PriceAlertType, PriceAlerts};
use push_notification::{GorushNotification, PushNotification};

use super::repository::Repository;

#[derive(Clone)]
pub struct PriceAlertClient {
    repository: Arc<dyn Repository>,
}

impl PriceAlertClient {
    pub(crate) fn new(repository: Arc<dyn Repository>) -> Self {
        Self { repository }
    }

    pub async fn get_price_alerts(&self, device_id: &str, asset_id: Option<&AssetId>) -> Result<PriceAlerts, Box<dyn Error + Send + Sync>> {
        Ok(self.repository.get_device_price_alerts(device_id.to_string(), asset_id.cloned()).await?)
    }

    pub async fn add_price_alerts(&self, device_id: &str, price_alerts: PriceAlerts) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let added = self.repository.add_price_alerts(device_id.to_string(), price_alerts.clone()).await?;
        let formatter = NumberFormatter::new();
        for alert in &price_alerts {
            let target = match alert.price_percent_change {
                Some(percent) => Some(formatter.percent(percent)),
                None => alert.price.and_then(|price| formatter.currency(price, alert.currency.as_ref())),
            };
            let alert_type = alert.notification_type();
            info_with_fields!(
                "price alert enabled",
                chain = alert.asset_id.chain.as_ref(),
                asset_id = alert.asset_id.to_string(),
                alert_type = alert_type.as_ref(),
                target = target.unwrap_or_default()
            );
        }
        Ok(added)
    }

    pub async fn delete_price_alerts(&self, device_id: &str, price_alerts: PriceAlerts) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let ids = price_alerts.iter().map(PriceAlert::id).collect::<HashSet<_>>().into_iter().collect();
        Ok(self.repository.delete_price_alerts(device_id.to_string(), ids).await?)
    }

    pub async fn get_price_alerts_counts(&self) -> Result<HashMap<(Chain, PriceAlertNotificationType), i64>, Box<dyn Error + Send + Sync>> {
        let mut counts = HashMap::new();
        for (asset_id, notification_type, count) in self.repository.get_price_alerts_counts().await? {
            *counts.entry((asset_id.chain, notification_type)).or_default() += count;
        }
        Ok(counts)
    }

    pub async fn get_devices_to_alert(&self, rules: PriceAlertRules, primary_price_max_age: Duration) -> Result<Vec<PriceAlertNotification>, Box<dyn Error + Send + Sync>> {
        let now = DateTime::now();
        let notified_before = now - rules.notification_cooldown;
        Ok(self.repository.update_notified_price_alerts(rules, notified_before, now, primary_price_max_age).await?)
    }

    pub fn get_notifications_for_price_alerts(&self, notifications: Vec<PriceAlertNotification>) -> Vec<GorushNotification> {
        let formatter = NumberFormatter::new();
        let mut results = vec![];

        for alert in notifications {
            let Some(current_price) = formatter.currency(alert.price.price, alert.currency.as_ref()) else {
                info_with_fields!("unknown_currency_symbol", currency = alert.currency.as_ref());
                continue;
            };

            let change = formatter.percent(alert.price.price_change_percentage_24h);
            let localizer = LanguageLocalizer::new_with_language(alert.device.locale.as_ref());
            let asset_name = alert.asset.full_name();

            let target_price = alert.target.and_then(|value| formatter.currency(value, alert.currency.as_ref()));

            let message = match alert.alert_type {
                PriceAlertType::PriceUp | PriceAlertType::PriceDown | PriceAlertType::PriceMilestone => {
                    let Some(target_price) = &target_price else {
                        continue;
                    };
                    localizer.price_alert_target(&asset_name, target_price, &current_price, &change)
                }
                PriceAlertType::PriceChangesUp | PriceAlertType::PricePercentChangeUp => localizer.price_alert_up(&asset_name, &current_price, &change),
                PriceAlertType::PriceChangesDown | PriceAlertType::PricePercentChangeDown => localizer.price_alert_down(&asset_name, &current_price, &change),
                PriceAlertType::AllTimeHigh => localizer.price_alert_all_time_high(&alert.asset.name, &current_price),
            };

            let alert_type = alert.price_alert.notification_type();
            info_with_fields!(
                "price alert sent",
                chain = alert.asset.id.chain.as_ref(),
                asset_id = alert.asset.id.to_string(),
                alert_type = alert_type.as_ref(),
                trigger = alert.alert_type.as_ref(),
                target = target_price.unwrap_or_default(),
                price = current_price,
                change = change
            );

            let data = PushNotification::new_price_alert(alert.asset.id.clone());

            results.extend(GorushNotification::from_device(alert.device, message.title, message.description, data).map(|push| push.with_chain(alert.asset.chain())));
        }

        results
    }
}
