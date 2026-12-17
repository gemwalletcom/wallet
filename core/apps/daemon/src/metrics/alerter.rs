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

struct PriceAlertState {
    alerts: HashMap<(Chain, PriceAlertNotificationType), i64>,
    devices: i64,
}

#[derive(Default)]
pub struct AlerterMetrics {
    state: Mutex<Option<PriceAlertState>>,
}

impl PriceAlertMetrics for AlerterMetrics {
    fn record_price_alerts(&self, alerts: HashMap<(Chain, PriceAlertNotificationType), i64>, devices: i64) {
        *super::locked(&self.state) = Some(PriceAlertState { alerts, devices });
    }
}

impl MetricsProvider for AlerterMetrics {
    fn register(&self, registry: &mut MetricsRegistry) {
        let alerts = Family::<PriceAlertLabels, Gauge>::default();
        let devices = Family::<(), Gauge>::default();

        if let Some(state) = super::locked(&self.state).as_ref() {
            for ((chain, notification_type), count) in &state.alerts {
                let labels = PriceAlertLabels {
                    chain: *chain,
                    notification_type: *notification_type,
                };
                alerts.get_or_create(&labels).set(*count);
            }
            devices.get_or_create(&()).set(state.devices);
        }

        registry.register("price_alerts", "Price alerts stored", alerts);
        registry.register("price_alerts_devices", "Devices with price alerts", devices);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_encodes_price_alerts() {
        let metrics = AlerterMetrics::default();

        let mut registry = MetricsRegistry::new();
        metrics.register(&mut registry);
        assert!(!registry.encode().contains("price_alerts"));

        metrics.record_price_alerts(
            HashMap::from([
                ((Chain::Ethereum, PriceAlertNotificationType::Auto), 5),
                ((Chain::Ethereum, PriceAlertNotificationType::PricePercentChange), 2),
                ((Chain::Solana, PriceAlertNotificationType::Price), 1),
            ]),
            3,
        );

        let mut registry = MetricsRegistry::new();
        metrics.register(&mut registry);
        let output = registry.encode();

        assert!(output.contains(r#"price_alerts{chain="ethereum",type="auto"} 5"#));
        assert!(output.contains(r#"price_alerts{chain="ethereum",type="pricePercentChange"} 2"#));
        assert!(output.contains(r#"price_alerts{chain="solana",type="price"} 1"#));
        assert!(output.contains("price_alerts_devices 3\n"));
    }
}
