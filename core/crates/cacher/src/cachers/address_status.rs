use std::error::Error;

use async_trait::async_trait;
use primitives::{AddressStatus, ChainAddress};

use crate::{CacheKey, CacherClient};

#[async_trait]
pub trait AddressStatusCacher: Send + Sync {
    async fn address_statuses(&self, address: &ChainAddress) -> Result<Option<Vec<AddressStatus>>, Box<dyn Error + Send + Sync>>;
    async fn set_address_statuses(&self, address: &ChainAddress, statuses: &[AddressStatus]) -> Result<(), Box<dyn Error + Send + Sync>>;
    async fn last_address_statuses(&self, address: &ChainAddress) -> Result<Vec<AddressStatus>, Box<dyn Error + Send + Sync>>;
    async fn set_last_address_statuses(&self, address: &ChainAddress, statuses: &[AddressStatus]) -> Result<(), Box<dyn Error + Send + Sync>>;
}

#[async_trait]
impl AddressStatusCacher for CacherClient {
    async fn address_statuses(&self, address: &ChainAddress) -> Result<Option<Vec<AddressStatus>>, Box<dyn Error + Send + Sync>> {
        self.get(CacheKey::AddressStatus(address.chain.as_ref(), &address.address)).await
    }

    async fn set_address_statuses(&self, address: &ChainAddress, statuses: &[AddressStatus]) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.set(CacheKey::AddressStatus(address.chain.as_ref(), &address.address), &statuses).await
    }

    async fn last_address_statuses(&self, address: &ChainAddress) -> Result<Vec<AddressStatus>, Box<dyn Error + Send + Sync>> {
        Ok(self.get(CacheKey::LastAddressStatus(address.chain.as_ref(), &address.address)).await?.unwrap_or_default())
    }

    async fn set_last_address_statuses(&self, address: &ChainAddress, statuses: &[AddressStatus]) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.set(CacheKey::LastAddressStatus(address.chain.as_ref(), &address.address), &statuses).await
    }
}
