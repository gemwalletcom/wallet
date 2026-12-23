use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use chain_providers::ChainProviders;
use futures::{StreamExt, stream};
use gem_tracing::{error_with_fields, info_with_fields};
use primitives::{Chain, PerpetualPosition};

use super::PerpetualMetrics;

#[derive(Clone, Copy)]
pub struct PerpetualPositionClassifierConfig {
    pub trigger_bps: i64,
    pub liquidation_bps: i64,
    pub concurrency: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AddressActivity {
    Dormant,
    Open,
    Priority,
}

pub struct PerpetualPositionClassifier {
    chain: Chain,
    providers: Arc<ChainProviders>,
    addresses: CacherClient,
    config: PerpetualPositionClassifierConfig,
    metrics: Arc<dyn PerpetualMetrics>,
}

impl PerpetualPositionClassifier {
    pub fn new(chain: Chain, providers: Arc<ChainProviders>, addresses: CacherClient, config: PerpetualPositionClassifierConfig, metrics: Arc<dyn PerpetualMetrics>) -> Self {
        Self {
            chain,
            providers,
            addresses,
            config,
            metrics,
        }
    }

    pub async fn classify(&self) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let addresses = self.addresses.active_addresses(self.chain).await?;
        let current_priority = self.addresses.priority_addresses(self.chain).await?.into_iter().collect::<HashSet<_>>();

        let results = stream::iter(addresses.iter().cloned())
            .map(|address| async move {
                let result = self.activity(&address).await;
                (address, result)
            })
            .buffered(self.config.concurrency)
            .collect::<Vec<_>>()
            .await;

        let is_complete = results.iter().all(|(_, result)| result.is_ok());
        let mut open_addresses = Vec::new();
        let mut dormant_addresses = Vec::new();
        let mut priority_addresses = Vec::new();
        let mut open_positions = Vec::new();
        for (address, result) in results {
            match result {
                Ok((activity, positions)) => {
                    open_positions.extend(positions);
                    match activity {
                        AddressActivity::Dormant => dormant_addresses.push(address),
                        AddressActivity::Open => open_addresses.push(address),
                        AddressActivity::Priority => {
                            priority_addresses.push(address.clone());
                            open_addresses.push(address);
                        }
                    }
                }
                Err(error) => {
                    if current_priority.contains(&address) {
                        priority_addresses.push(address.clone());
                    }
                    error_with_fields!("perpetual_classifier", &*error, chain = self.chain.as_ref(), address = address);
                }
            }
        }

        self.addresses.add_active_addresses(self.chain, &open_addresses).await?;
        self.addresses.remove_active_addresses(self.chain, &dormant_addresses).await?;
        self.addresses.set_priority_addresses(self.chain, &priority_addresses).await?;

        info_with_fields!(
            "perpetual_classifier",
            chain = self.chain.as_ref(),
            checked = addresses.len(),
            positions = open_positions.len(),
            open = open_addresses.len(),
            priority = priority_addresses.len(),
            dormant = dormant_addresses.len()
        );
        if is_complete {
            self.metrics.record_positions(self.chain, open_positions);
        }

        Ok(addresses.len())
    }

    async fn activity(&self, address: &str) -> Result<(AddressActivity, Vec<PerpetualPosition>), Box<dyn Error + Send + Sync>> {
        let positions = self.providers.get_perpetual_positions_for_classification(self.chain, address.to_string()).await?;
        if let Some(activity) = positions_activity(&positions, self.config) {
            return Ok((activity, positions));
        }
        match self.providers.has_perpetual_open_orders(self.chain, address.to_string()).await? {
            true => Ok((AddressActivity::Open, positions)),
            false => Ok((AddressActivity::Dormant, positions)),
        }
    }
}

fn positions_activity(positions: &[PerpetualPosition], config: PerpetualPositionClassifierConfig) -> Option<AddressActivity> {
    if positions.iter().any(|position| is_priority_position(position, config)) {
        return Some(AddressActivity::Priority);
    }
    (!positions.is_empty()).then_some(AddressActivity::Open)
}

fn bps_to_ratio(bps: i64) -> f64 {
    bps as f64 / 10_000.0
}

fn is_priority_position(position: &PerpetualPosition, config: PerpetualPositionClassifierConfig) -> bool {
    let Some(mark_price) = current_mark_price(position) else {
        return false;
    };

    let near = |target: f64, threshold_bps: i64| relative_distance(mark_price, target).is_some_and(|d| d <= bps_to_ratio(threshold_bps));

    let near_liquidation = position.liquidation_price.is_some_and(|p| near(p, config.liquidation_bps));
    let near_auto_close = position.take_profit.as_ref().is_some_and(|o| near(o.price, config.trigger_bps)) || position.stop_loss.as_ref().is_some_and(|o| near(o.price, config.trigger_bps));

    near_liquidation || near_auto_close
}

fn current_mark_price(position: &PerpetualPosition) -> Option<f64> {
    if position.size > 0.0 && position.size_value > 0.0 { Some(position.size_value / position.size) } else { None }
}

fn relative_distance(current: f64, target: f64) -> Option<f64> {
    if current <= 0.0 || target <= 0.0 { None } else { Some((target - current).abs() / current) }
}

#[cfg(test)]
mod tests {
    use std::slice;

    use super::*;
    use primitives::{PerpetualOrderType, PerpetualTriggerOrder};

    #[test]
    fn test_positions_activity() {
        let config = PerpetualPositionClassifierConfig::mock();
        let far = PerpetualPosition {
            liquidation_price: Some(50.0),
            ..PerpetualPosition::mock()
        };

        assert_eq!(positions_activity(&[], config), None);
        assert_eq!(positions_activity(slice::from_ref(&far), config), Some(AddressActivity::Open));
        assert_eq!(positions_activity(&[far, PerpetualPosition::mock()], config), Some(AddressActivity::Priority));
    }

    #[test]
    fn test_near_liquidation() {
        assert!(is_priority_position(&PerpetualPosition::mock(), PerpetualPositionClassifierConfig::mock()));
    }

    #[test]
    fn test_near_auto_close() {
        let position = PerpetualPosition {
            liquidation_price: Some(50.0),
            take_profit: Some(PerpetualTriggerOrder {
                price: 100.5,
                order_type: PerpetualOrderType::Limit,
                order_id: "1".to_string(),
            }),
            ..PerpetualPosition::mock()
        };
        let config = PerpetualPositionClassifierConfig {
            liquidation_bps: 100,
            ..PerpetualPositionClassifierConfig::mock()
        };

        assert!(is_priority_position(&position, config));
    }

    #[test]
    fn test_not_priority_when_far() {
        let position = PerpetualPosition {
            liquidation_price: Some(50.0),
            stop_loss: Some(PerpetualTriggerOrder {
                price: 80.0,
                order_type: PerpetualOrderType::Market,
                order_id: "2".to_string(),
            }),
            ..PerpetualPosition::mock()
        };
        let config = PerpetualPositionClassifierConfig {
            liquidation_bps: 100,
            ..PerpetualPositionClassifierConfig::mock()
        };

        assert!(!is_priority_position(&position, config));
    }
}
