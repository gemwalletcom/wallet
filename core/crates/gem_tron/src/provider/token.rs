use async_trait::async_trait;
use chain_traits::ChainToken;
use std::error::Error;

use gem_client::Client;
use primitives::Asset;

use crate::provider::token_mapper::map_token_data;
use crate::rpc::TronProvider;
use crate::rpc::constants::{DECIMALS_SELECTOR, NAME_SELECTOR, SYMBOL_SELECTOR};

#[async_trait]
impl<C: Client> ChainToken for TronProvider<C> {
    async fn get_token_data(&self, token_id: String) -> Result<Asset, Box<dyn Error + Send + Sync>> {
        let (name, symbol, decimals) = futures::try_join!(
            self.trigger_constant_contract(&token_id, NAME_SELECTOR, ""),
            self.trigger_constant_contract(&token_id, SYMBOL_SELECTOR, ""),
            self.trigger_constant_contract(&token_id, DECIMALS_SELECTOR, ""),
        )?;
        map_token_data(token_id, &name, &symbol, &decimals)
    }

    fn get_is_token_address(&self, token_id: &str) -> bool {
        token_id.starts_with("T") && token_id.len() >= 30
    }
}

#[cfg(test)]
mod tests {
    use gem_client::testkit::MockClient;

    use super::*;
    use crate::rpc::TronClient;

    #[tokio::test]
    async fn test_get_token_data_reverted_contract() {
        let client = MockClient::new().with_post(|_, _| Ok(include_bytes!("../../testdata/trigger_constant_contract_reverted.json").to_vec()));
        let provider = TronProvider::new_rpc_only(TronClient::new(client));

        assert!(ChainToken::get_token_data(&provider, "TKzxdSv2FZKQrEqkKVgp5DcwEXBEKMg2Ax".to_string()).await.is_err());
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_USDT_TOKEN_ID, create_test_client};

    #[tokio::test]
    async fn test_get_token_data() {
        let tron_client = create_test_client();

        let asset = ChainToken::get_token_data(&tron_client, TEST_USDT_TOKEN_ID.to_string()).await.unwrap();

        assert_eq!(asset.symbol, "USDT");
        assert_eq!(asset.decimals, 6);
        assert_eq!(asset.id.token_id, Some(TEST_USDT_TOKEN_ID.to_string()));
    }

    #[tokio::test]
    async fn test_get_is_token_address() {
        let tron_client = create_test_client();

        assert!(tron_client.get_is_token_address(TEST_USDT_TOKEN_ID));
        assert!(!tron_client.get_is_token_address("TLyqzVGLV1srkB7dToTAEqgDSfPtXRJZYH"));
        assert!(!tron_client.get_is_token_address("invalid"));
    }
}
