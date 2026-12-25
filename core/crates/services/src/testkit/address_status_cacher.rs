use std::collections::HashMap;
use std::error::Error;
use std::sync::Mutex;

use async_trait::async_trait;
use cacher::AddressStatusCacher;
use primitives::{AddressStatus, ChainAddress};

#[derive(Default)]
pub(crate) struct MemoryAddressStatusCacher {
    statuses: Mutex<HashMap<ChainAddress, Vec<AddressStatus>>>,
    last_statuses: Mutex<HashMap<ChainAddress, Vec<AddressStatus>>>,
}

impl MemoryAddressStatusCacher {
    pub(crate) fn expire(&self) {
        self.statuses.lock().unwrap().clear();
    }
}

#[async_trait]
impl AddressStatusCacher for MemoryAddressStatusCacher {
    async fn address_statuses(&self, address: &ChainAddress) -> Result<Option<Vec<AddressStatus>>, Box<dyn Error + Send + Sync>> {
        Ok(self.statuses.lock().unwrap().get(address).cloned())
    }

    async fn set_address_statuses(&self, address: &ChainAddress, statuses: &[AddressStatus]) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.statuses.lock().unwrap().insert(address.clone(), statuses.to_vec());
        Ok(())
    }

    async fn last_address_statuses(&self, address: &ChainAddress) -> Result<Vec<AddressStatus>, Box<dyn Error + Send + Sync>> {
        Ok(self.last_statuses.lock().unwrap().get(address).cloned().unwrap_or_default())
    }

    async fn set_last_address_statuses(&self, address: &ChainAddress, statuses: &[AddressStatus]) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.last_statuses.lock().unwrap().insert(address.clone(), statuses.to_vec());
        Ok(())
    }
}
