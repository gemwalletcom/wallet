use std::error::Error;

use primitives::Chain;

use crate::{CacheKey, CacherClient};

impl CacherClient {
    pub async fn active_addresses(&self, chain: Chain) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
        Ok(self.set_members(&[CacheKey::PerpetualActiveAddresses(chain.as_ref())]).await?.into_iter().flatten().collect())
    }

    pub async fn add_active_addresses(&self, chain: Chain, addresses: &[String]) -> Result<usize, Box<dyn Error + Send + Sync>> {
        self.add_to_set(CacheKey::PerpetualActiveAddresses(chain.as_ref()), addresses).await
    }

    pub async fn remove_active_addresses(&self, chain: Chain, addresses: &[String]) -> Result<usize, Box<dyn Error + Send + Sync>> {
        self.remove_from_set(CacheKey::PerpetualActiveAddresses(chain.as_ref()), addresses).await
    }

    pub async fn priority_addresses(&self, chain: Chain) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
        Ok(self.get::<Vec<String>>(CacheKey::PerpetualPriorityAddresses(chain.as_ref())).await?.unwrap_or_default())
    }

    pub async fn set_priority_addresses(&self, chain: Chain, addresses: &[String]) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.set(CacheKey::PerpetualPriorityAddresses(chain.as_ref()), &addresses).await
    }

    pub async fn checkpoint(&self, chain: Chain, address: &str) -> Result<Option<u64>, Box<dyn Error + Send + Sync>> {
        self.get(CacheKey::PerpetualObserverCheckpoint(chain.as_ref(), address)).await
    }

    pub async fn set_checkpoint(&self, chain: Chain, address: &str, timestamp: u64) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.set(CacheKey::PerpetualObserverCheckpoint(chain.as_ref(), address), &timestamp).await
    }
}
