use std::collections::BTreeMap;
use std::sync::Mutex;

use metrics::{Family, Gauge, LabelEncoder, LabelSet, MetricsRegistry};
use primitives::{Chain, PerpetualPosition};
use services::perpetuals::PerpetualMetrics;

use super::MetricsProvider;

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
struct PositionLabels {
    chain: Chain,
    market: String,
    direction: String,
}

impl LabelSet for PositionLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("chain", self.chain.as_ref());
        encoder.add("market", &self.market);
        encoder.add("direction", &self.direction);
    }
}

#[derive(Default)]
struct PositionTotals {
    count: i64,
    value_usd: f64,
    pnl_usd: f64,
}

#[derive(Default)]
pub struct PerpetualPositionMetrics {
    positions: Mutex<BTreeMap<Chain, Vec<PerpetualPosition>>>,
}

impl PerpetualMetrics for PerpetualPositionMetrics {
    fn record_positions(&self, chain: Chain, positions: Vec<PerpetualPosition>) {
        super::locked(&self.positions).insert(chain, positions);
    }
}

impl MetricsProvider for PerpetualPositionMetrics {
    fn register(&self, registry: &mut MetricsRegistry) {
        let mut totals = BTreeMap::<PositionLabels, PositionTotals>::new();
        for (chain, positions) in super::locked(&self.positions).iter() {
            for position in positions {
                let labels = PositionLabels {
                    chain: *chain,
                    market: position.perpetual_id.symbol.clone(),
                    direction: position.direction.as_ref().to_string(),
                };
                let total = totals.entry(labels).or_default();
                total.count += 1;
                total.value_usd += position.size_value;
                total.pnl_usd += position.pnl;
            }
        }

        let (count, value, pnl) = (Family::<PositionLabels, Gauge>::default(), Family::<PositionLabels, Gauge>::default(), Family::<PositionLabels, Gauge>::default());
        for (labels, total) in &totals {
            count.get_or_create(labels).set(total.count);
            value.get_or_create(labels).set(total.value_usd.round() as i64);
            pnl.get_or_create(labels).set(total.pnl_usd.round() as i64);
        }
        registry.register("perpetuals_positions", "Open positions of the wallets the worker follows", count);
        registry.register("perpetuals_positions_value_usd", "Value of the open positions", value);
        registry.register("perpetuals_positions_pnl_usd", "Unrealized profit of the open positions", pnl);
    }
}

#[cfg(test)]
mod tests {
    use primitives::PerpetualDirection;

    use super::*;

    #[test]
    fn test_register_totals_positions_by_market_and_direction() {
        let metrics = PerpetualPositionMetrics::default();
        let long = PerpetualPosition { pnl: -2.6, ..PerpetualPosition::mock() };
        let short = PerpetualPosition {
            direction: PerpetualDirection::Short,
            ..PerpetualPosition::mock()
        };
        metrics.record_positions(Chain::HyperCore, vec![short.clone()]);
        metrics.record_positions(Chain::HyperCore, vec![long.clone(), long, short]);

        let mut registry = MetricsRegistry::new();
        metrics.register(&mut registry);
        let output = registry.encode();

        assert!(output.contains(r#"perpetuals_positions{chain="hypercore",market="BTC",direction="long"} 2"#));
        assert!(output.contains(r#"perpetuals_positions{chain="hypercore",market="BTC",direction="short"} 1"#));
        assert!(output.contains(r#"perpetuals_positions_value_usd{chain="hypercore",market="BTC",direction="long"} 200"#));
        assert!(output.contains(r#"perpetuals_positions_pnl_usd{chain="hypercore",market="BTC",direction="long"} -5"#));
    }
}
