use std::error::Error;

use async_trait::async_trait;
use blockscout::Client as BlockscoutClient;
use gem_client::Client;
use primitives::{Chain, ScanProvider};

use super::mapper;
use crate::{AddressPoisoningProvider, AddressPoisoningTarget, ScanResult};

pub struct BlockscoutProvider<C: Client + Clone> {
    client: C,
    api_key: String,
}

impl<C: Client + Clone> BlockscoutProvider<C> {
    pub const NAME: &'static str = "Blockscout";

    pub fn new(client: C, api_key: &str) -> Self {
        Self { client, api_key: api_key.to_string() }
    }
}

#[async_trait]
impl<C: Client + Clone> AddressPoisoningProvider for BlockscoutProvider<C> {
    fn provider(&self) -> ScanProvider {
        ScanProvider::Blockscout
    }

    fn supports_chain(&self, chain: Chain) -> bool {
        mapper::map_chain(chain).is_ok()
    }

    async fn scan_address_poisoning(&self, target: &AddressPoisoningTarget) -> Result<ScanResult<AddressPoisoningTarget>, Box<dyn Error + Send + Sync>> {
        let client = BlockscoutClient::new(self.client.clone(), mapper::map_chain(target.target.chain)?, self.api_key.clone());
        let is_malicious = client.get_address(&target.target.address).await?.is_scam;
        Ok(ScanResult {
            target: target.clone(),
            is_malicious,
            reason: is_malicious.then(|| "is_scam".to_string()),
            provider: Self::NAME.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use blockscout::testkit::{ADDRESS, ADDRESS_SCAM};
    use gem_client::testkit::MockClient;

    use super::*;
    use crate::AddressTarget;

    fn target(chain: Chain, address: &str) -> AddressPoisoningTarget {
        AddressPoisoningTarget {
            target: AddressTarget { chain, address: address.to_string() },
            user_address: "0x938915fd4b7c188a21ad73ed655ae1f18c334146".to_string(),
        }
    }

    #[tokio::test]
    async fn test_scan_address_poisoning() {
        let client = MockClient::new().with_get(|path| {
            let response = match path {
                "/1/api/v2/addresses/0xd9A1C3788D81257612E2581A6ea0aDa244853a91?apikey=key" => ADDRESS_SCAM,
                "/8453/api/v2/addresses/0x00000000219ab540356cBB839Cbe05303d7705Fa?apikey=key" => ADDRESS,
                _ => panic!("unexpected path: {path}"),
            };
            Ok(response.as_bytes().to_vec())
        });
        let provider = BlockscoutProvider::new(client, "key");

        let scam = provider.scan_address_poisoning(&target(Chain::Ethereum, "0xd9A1C3788D81257612E2581A6ea0aDa244853a91")).await.unwrap();
        let clean = provider.scan_address_poisoning(&target(Chain::Base, "0x00000000219ab540356cBB839Cbe05303d7705Fa")).await.unwrap();

        assert!(scam.is_malicious);
        assert_eq!(scam.reason.as_deref(), Some("is_scam"));
        assert_eq!(scam.provider, "Blockscout");
        assert!(!clean.is_malicious);
        assert_eq!(clean.reason, None);
    }

    #[tokio::test]
    async fn test_unsupported_chain_is_an_error() {
        let provider = BlockscoutProvider::new(MockClient::new(), "key");

        assert!(!provider.supports_chain(Chain::SmartChain));
        assert!(provider.scan_address_poisoning(&target(Chain::SmartChain, "0x1")).await.is_err());
    }
}
