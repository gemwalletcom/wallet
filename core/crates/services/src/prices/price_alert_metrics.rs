use std::collections::HashMap;

use primitives::{Chain, PriceAlertNotificationType};

pub trait PriceAlertMetrics: Send + Sync {
    fn record_price_alerts(&self, alerts: HashMap<(Chain, PriceAlertNotificationType), i64>, devices: i64);
}
