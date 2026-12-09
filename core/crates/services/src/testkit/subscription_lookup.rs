use std::collections::HashSet;
use std::sync::Mutex;

use async_trait::async_trait;
use primitives::{Chain, DeviceSubscription};
use storage::DatabaseError;

use crate::subscriptions::repository::Repository;

#[derive(Default)]
pub(crate) struct MemorySubscriptionRepository {
    reads: Mutex<usize>,
    subscriptions: Mutex<Vec<DeviceSubscription>>,
}

impl MemorySubscriptionRepository {
    pub(crate) fn reads(&self) -> usize {
        *self.reads.lock().unwrap()
    }

    pub(crate) fn set_subscriptions(&self, subscriptions: Vec<DeviceSubscription>) {
        *self.subscriptions.lock().unwrap() = subscriptions;
    }
}

#[async_trait]
impl Repository for MemorySubscriptionRepository {
    async fn get_subscriptions_for_addresses(&self, chain: Chain, addresses: Vec<String>) -> Result<Vec<DeviceSubscription>, DatabaseError> {
        *self.reads.lock().unwrap() += 1;
        let addresses = addresses.into_iter().collect::<HashSet<_>>();
        Ok(self
            .subscriptions
            .lock()
            .unwrap()
            .iter()
            .filter(|subscription| subscription.chain == chain && addresses.contains(&subscription.address))
            .cloned()
            .collect())
    }
}
