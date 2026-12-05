use std::error::Error;

use gem_client::Client;

use crate::{AddressLookupTableAccount, provider::address_lookup_table_mapper::map_address_lookup_tables, rpc::SolanaClient};

impl<C: Client + Clone> SolanaClient<C> {
    pub async fn get_address_lookup_tables(&self, addresses: &[String]) -> Result<Vec<AddressLookupTableAccount>, Box<dyn Error + Send + Sync>> {
        if addresses.is_empty() {
            return Ok(Vec::new());
        }
        let accounts = self.get_multiple_accounts(addresses.to_vec()).await?;
        map_address_lookup_tables(addresses, accounts.value)
    }
}
