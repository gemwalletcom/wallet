use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;

use cacher::{CacherClient, PerpetualAddressTier};
use chain_providers::ChainProviders;
use futures::{StreamExt, stream};
use gem_tracing::{error_with_fields, info_with_fields};
use primitives::{Chain, PerpetualPosition};

use super::repository::Repository;
use crate::subscriptions::SubscriptionLookup;

#[derive(Clone, Copy)]
pub struct PerpetualPositionClassifierConfig {
    pub trigger_bps: i64,
    pub liquidation_bps: i64,
    pub concurrency: usize,
}

pub struct PerpetualPositionClassifier {
    chain: Chain,
    providers: Arc<ChainProviders>,
    repository: Arc<dyn Repository>,
    subscription_lookup: Arc<SubscriptionLookup>,
    addresses: CacherClient,
    config: PerpetualPositionClassifierConfig,
}

impl PerpetualPositionClassifier {
    pub(crate) fn new(chain: Chain, providers: Arc<ChainProviders>, repository: Arc<dyn Repository>, subscription_lookup: Arc<SubscriptionLookup>, addresses: CacherClient, config: PerpetualPositionClassifierConfig) -> Self {
        Self {
            chain,
            providers,
            repository,
            subscription_lookup,
            addresses,
            config,
        }
    }

    pub async fn classify(&self) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let addresses = tracked_addresses(self.chain, self.repository.as_ref(), &self.subscription_lookup).await?;
        let current_active = self.get_address_set(PerpetualAddressTier::Active).await?;
        let current_priority = self.get_address_set(PerpetualAddressTier::Priority).await?;

        let mut active_addresses = Vec::new();
        let mut priority_addresses = Vec::new();

        let results = stream::iter(addresses.iter().cloned())
            .map(|address| async move {
                let result = self.providers.get_perpetual_positions_for_classification(self.chain, address.clone()).await;
                (address, result)
            })
            .buffered(self.config.concurrency)
            .collect::<Vec<_>>()
            .await;

        for (address, result) in results {
            match result {
                Ok(positions) => {
                    if !positions.is_empty() {
                        active_addresses.push(address.clone());
                        if positions.iter().any(|p| is_priority_position(p, self.config)) {
                            priority_addresses.push(address);
                        }
                    }
                }
                Err(error) => {
                    if current_active.contains(address.as_str()) {
                        active_addresses.push(address.clone());
                    }
                    if current_priority.contains(address.as_str()) {
                        priority_addresses.push(address.clone());
                    }
                    error_with_fields!("perpetual_classifier", &*error, chain = self.chain.as_ref(), address = address);
                }
            }
        }

        self.addresses.set_addresses(self.chain, PerpetualAddressTier::Active, &active_addresses).await?;
        self.addresses.set_addresses(self.chain, PerpetualAddressTier::Priority, &priority_addresses).await?;

        info_with_fields!(
            "perpetual_classifier",
            chain = self.chain.as_ref(),
            tracked = addresses.len(),
            active = active_addresses.len(),
            priority = priority_addresses.len()
        );

        Ok(addresses.len())
    }

    async fn get_address_set(&self, tier: PerpetualAddressTier) -> Result<HashSet<String>, Box<dyn Error + Send + Sync>> {
        Ok(self.addresses.addresses(self.chain, tier).await?.into_iter().collect())
    }
}

async fn tracked_addresses(chain: Chain, repository: &dyn Repository, subscription_lookup: &SubscriptionLookup) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
    let provider = chain.perpetual_provider().ok_or_else(|| format!("perpetuals unsupported on {chain}"))?;
    let candidates = repository.get_perpetual_addresses(provider).await?;
    let subscribed = subscription_lookup.get(chain, candidates).await?;
    Ok(subscribed.into_iter().map(|subscription| subscription.address).collect::<HashSet<_>>().into_iter().collect())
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
    use super::*;
    use crate::ConfigCacher;
    use crate::testkit::{MemoryConfigRepository, MemorySubscriptionAddressCacher, MemorySubscriptionRepository};
    use primitives::perpetual::PerpetualAddress;
    use primitives::{DeviceSubscription, PerpetualOrderType, PerpetualProvider, PerpetualTriggerOrder};
    use storage::DatabaseError;

    struct ReferredAddresses(Vec<String>);

    #[async_trait::async_trait]
    impl Repository for ReferredAddresses {
        async fn get_perpetual_addresses(&self, _provider: PerpetualProvider) -> Result<Vec<String>, DatabaseError> {
            Ok(self.0.clone())
        }

        async fn set_perpetual_addresses(&self, addresses: Vec<PerpetualAddress>) -> Result<usize, DatabaseError> {
            Ok(addresses.len())
        }
    }

    #[tokio::test]
    async fn test_tracked_addresses_are_subscribed_referrals() {
        let repository = ReferredAddresses(vec!["0x1".to_string(), "0x2".to_string()]);
        let subscriptions = Arc::new(MemorySubscriptionRepository::default());
        let subscription = DeviceSubscription {
            chain: Chain::HyperCore,
            ..DeviceSubscription::mock("0x1")
        };
        subscriptions.set_subscriptions(vec![subscription.clone(), subscription]);
        let lookup = SubscriptionLookup::new(subscriptions, Arc::new(MemorySubscriptionAddressCacher::default()), Arc::new(ConfigCacher::new(Arc::new(MemoryConfigRepository::new()))));

        assert_eq!(tracked_addresses(Chain::HyperCore, &repository, &lookup).await.unwrap(), vec!["0x1".to_string()]);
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
