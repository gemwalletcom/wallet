use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;

use primitives::{Chain, DeviceSubscription};

pub(crate) mod repository;

use repository::Repository;

use crate::Services;

pub(crate) struct SubscriptionLookup {
    repository: Arc<dyn Repository>,
}

impl SubscriptionLookup {
    pub(crate) fn new(repository: Arc<dyn Repository>) -> Self {
        Self { repository }
    }

    pub(crate) async fn get(&self, chain: Chain, addresses: Vec<String>) -> Result<Vec<DeviceSubscription>, Box<dyn Error + Send + Sync>> {
        let addresses = addresses.into_iter().collect::<HashSet<_>>();
        if addresses.is_empty() {
            return Ok(vec![]);
        }
        Ok(self.repository.get_subscriptions_for_addresses(chain, addresses.into_iter().collect()).await?)
    }
}

impl Services {
    pub(crate) fn subscription_lookup(&self) -> Arc<SubscriptionLookup> {
        Arc::new(SubscriptionLookup::new(Arc::new(repository::PostgresRepository::new(self.database()))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::MemorySubscriptionRepository;

    #[tokio::test]
    async fn test_get_skips_repository_without_addresses() {
        let repository = Arc::new(MemorySubscriptionRepository::default());
        let lookup = SubscriptionLookup::new(repository.clone());

        assert!(lookup.get(Chain::Ethereum, vec![]).await.unwrap().is_empty());
        assert_eq!(repository.reads(), 0);
    }

    #[tokio::test]
    async fn test_get_filters_chain_and_addresses() {
        let repository = Arc::new(MemorySubscriptionRepository::default());
        let lookup = SubscriptionLookup::new(repository.clone());
        let address = "0x123".to_string();
        repository.set_subscriptions(vec![
            DeviceSubscription::mock(&address),
            DeviceSubscription {
                chain: Chain::Bitcoin,
                ..DeviceSubscription::mock(&address)
            },
            DeviceSubscription::mock("0x456"),
        ]);

        let subscriptions = lookup.get(Chain::Ethereum, vec![address.clone(), address.clone()]).await.unwrap();
        assert_eq!(subscriptions.len(), 1);
        assert_eq!(subscriptions[0].chain, Chain::Ethereum);
        assert_eq!(subscriptions[0].address, address);
        assert_eq!(repository.reads(), 1);
    }
}
