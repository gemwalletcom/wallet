use std::error::Error;

use async_trait::async_trait;
use chain_traits::ChainAddressStatus;
use gem_client::Client;
use primitives::AddressStatus;

use crate::{provider::address_mapper, rpc::EthereumProvider};

#[async_trait]
impl<C: Client + Clone> ChainAddressStatus for EthereumProvider<C> {
    async fn get_address_status(&self, address: String) -> Result<Vec<AddressStatus>, Box<dyn Error + Sync + Send>> {
        address_mapper::map_address_status(&self.get_code(&address).await?)
    }
}
