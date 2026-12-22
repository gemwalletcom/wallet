use std::collections::HashMap;
use std::sync::Mutex;

use metrics::{Family, Gauge, LabelEncoder, LabelSet, MetricsRegistry};
use primitives::{Chain, PriceAlertNotificationType};
use services::prices::PriceAlertMetrics;

use super::MetricsProvider;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct PriceAlertLabels {
    chain: Chain,
    notification_type: PriceAlertNotificationType,
}

impl LabelSet for PriceAlertLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("chain", self.chain.as_ref());
        encoder.add("type", self.notification_type.as_ref());
    }
}

#[derive(Default)]
pub struct AlerterMetrics {
    price_alerts: Mutex<HashMap<(Chain, PriceAlertNotificationType), i64>>,
}

impl PriceAlertMetrics for AlerterMetrics {
    fn record_price_alerts(&self, alerts: HashMap<(Chain, PriceAlertNotificationType), i64>) {
        *super::locked(&self.price_alerts) = alerts;
    }
}

impl MetricsProvider for AlerterMetrics {
    fn register(&self, registry: &mut MetricsRegistry) {
        let price_alerts = Family::<PriceAlertLabels, Gauge>::default();
        for ((chain, notification_type), count) in super::locked(&self.price_alerts).iter() {
            let labels = PriceAlertLabels {
                chain: *chain,
                notification_type: *notification_type,
            };
            price_alerts.get_or_create(&labels).set(*count);
        }
        registry.register("price_alerts", "Price alerts stored", price_alerts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_encodes_price_alerts() {
        let metrics = AlerterMetrics::default();
        metrics.record_price_alerts(HashMap::from([
            ((Chain::Ethereum, PriceAlertNotificationType::Auto), 5),
            ((Chain::Ethereum, PriceAlertNotificationType::PricePercentChange), 2),
            ((Chain::Solana, PriceAlertNotificationType::Price), 1),
        ]));

        let mut registry = MetricsRegistry::new();
        metrics.register(&mut registry);
        let output = registry.encode();

        assert!(output.contains(r#"price_alerts{chain="ethereum",type="auto"} 5"#));
        assert!(output.contains(r#"price_alerts{chain="ethereum",type="pricePercentChange"} 2"#));
        assert!(output.contains(r#"price_alerts{chain="solana",type="price"} 1"#));
    }
}
