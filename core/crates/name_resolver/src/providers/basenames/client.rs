use std::error::Error;

use alloy_primitives::{Address, address};
use gem_evm::rpc::EthereumClient;
use gem_jsonrpc::JsonRpcClient;
use gem_reqwest::ReqwestClient;
use primitives::EVMChain;

use super::contract::{L2Resolver, Registry};
use crate::providers::ens::namehash;

const REGISTRY_ADDRESS: Address = address!("0xB94704422c2a1E396835A571837Aa5AE53285a95");

pub struct BasenamesClient {
    client: EthereumClient<ReqwestClient>,
}

impl BasenamesClient {
    pub fn new(client: ReqwestClient) -> Self {
        Self {
            client: EthereumClient::new(JsonRpcClient::new(client), EVMChain::Base),
        }
    }

    pub async fn get_address(&self, name: &str) -> Result<Address, Box<dyn Error + Send + Sync>> {
        let node = namehash(name);
        let resolver = self.client.call_contract(REGISTRY_ADDRESS, Registry::resolverCall { node }).await?;
        if resolver.is_zero() {
            return Ok(Address::ZERO);
        }
        self.client.call_contract(resolver, L2Resolver::addrCall { node }).await
    }
}
