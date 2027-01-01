use std::{
    error::Error,
    sync::atomic::{AtomicUsize, Ordering},
};

use async_trait::async_trait;
use fiat::IpAddressProvider;
use primitives::IPAddressInfo;

#[derive(Default)]
pub(crate) struct CountingIpAddressProvider {
    lookups: AtomicUsize,
}

impl CountingIpAddressProvider {
    pub(crate) fn lookups(&self) -> usize {
        self.lookups.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl IpAddressProvider for CountingIpAddressProvider {
    async fn get_ip_address(&self, ip_address: &str) -> Result<IPAddressInfo, Box<dyn Error + Send + Sync>> {
        self.lookups.fetch_add(1, Ordering::SeqCst);
        Ok(IPAddressInfo {
            alpha2: "DE".to_string(),
            state: String::new(),
            ip_address: ip_address.to_string(),
        })
    }
}
