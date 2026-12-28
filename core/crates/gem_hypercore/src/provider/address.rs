use std::error::Error;

use async_trait::async_trait;
use chain_traits::ChainAddressStatus;
use gem_client::Client;
use primitives::AddressStatus;

use crate::provider::address_mapper;
use crate::rpc::client::HyperCoreClient;

#[async_trait]
impl<C: Client> ChainAddressStatus for HyperCoreClient<C> {
    async fn get_address_status(&self, address: String) -> Result<Vec<AddressStatus>, Box<dyn Error + Sync + Send>> {
        let signers = self.get_multi_sig_signers(&address).await?;
        Ok(address_mapper::map_address_status(signers.as_ref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_get_address_status() {
        for (response, statuses) in [
            ("null", vec![]),
            (r#"{"authorizedUsers":["0x0000000000000000000000000000000000000001"],"threshold":1}"#, vec![AddressStatus::ExternallyControlled]),
        ] {
            let client = HyperCoreClient::mock_with_responses_by_request_type(vec![("userToMultiSigSigners", response.as_bytes().to_vec())]);

            assert_eq!(client.get_address_status("0x0000000000000000000000000000000000000002".to_string()).await.unwrap(), statuses);
        }
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, create_hypercore_test_client};

    #[tokio::test]
    async fn test_get_address_status_regular() -> Result<(), Box<dyn Error + Send + Sync>> {
        assert_eq!(create_hypercore_test_client().get_address_status(TEST_ADDRESS.to_string()).await?, vec![]);

        Ok(())
    }

    #[tokio::test]
    async fn test_get_address_status_multi_signature() -> Result<(), Box<dyn Error + Send + Sync>> {
        let status = create_hypercore_test_client().get_address_status("0xa23b4556090260828ff3f939d2dbdd4f318b5f1f".to_string()).await?;

        assert_eq!(status, vec![AddressStatus::ExternallyControlled]);

        Ok(())
    }
}
