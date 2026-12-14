use async_trait::async_trait;
use chain_traits::ChainToken;
use std::error::Error;

use gem_client::Client;
use primitives::Asset;

#[cfg(feature = "tvm")]
use crate::models::StackArg;
use crate::{address::Address, provider::token_mapper::map_token_data, rpc::client::TonClient};

#[cfg(feature = "tvm")]
const GET_WALLET_ADDRESS_METHOD: &str = "get_wallet_address";

#[cfg(feature = "tvm")]
impl<C: Client> TonClient<C> {
    pub async fn get_jetton_wallet_address(&self, owner: &str, jetton: &str) -> Result<Address, Box<dyn Error + Send + Sync>> {
        let owner = Address::parse(owner)?;
        let result = self.run_get_method(jetton, GET_WALLET_ADDRESS_METHOD, vec![StackArg::slice(owner.to_boc_base64()?)]).await?;
        Ok(result.ok(GET_WALLET_ADDRESS_METHOD)?.stack_address(0)?)
    }
}

#[async_trait]
impl<C: Client> ChainToken for TonClient<C> {
    async fn get_token_data(&self, token_id: String) -> Result<Asset, Box<dyn Error + Sync + Send>> {
        let token_id = Address::parse(&token_id)?.encode_bounceable();
        map_token_data(&token_id, &self.get_token_info(&token_id).await?)
    }

    fn get_is_token_address(&self, token_id: &str) -> bool {
        Address::parse(token_id).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use chain_traits::ChainToken;
    use primitives::asset_constants::{TON_USDT_ASSET_ID, TON_USDT_TOKEN_ID, TRON_USDT_TOKEN_ID};

    use crate::rpc::client::TonClient;

    const TON_USDT_NON_BOUNCEABLE: &str = "UQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_p0p";
    const TON_USDT_RAW: &str = "0:b113a994b5024a16719f69139328eb759596c38a25f59028b146fecdc3621dfe";

    #[tokio::test]
    async fn test_a_jetton_in_any_address_form_is_looked_up_and_named_by_its_bounceable_address() {
        for token_id in [TON_USDT_TOKEN_ID, TON_USDT_NON_BOUNCEABLE, TON_USDT_RAW] {
            let client = TonClient::mock_with_get("/api/v3/jetton/masters?address=EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs", include_bytes!("../../testdata/jetton_master_inline.json"));

            assert!(client.get_is_token_address(token_id), "{token_id}");
            assert_eq!(client.get_token_data(token_id.to_string()).await.unwrap().id, *TON_USDT_ASSET_ID, "{token_id}");
        }
    }

    #[test]
    fn test_text_or_another_network_address_is_not_a_jetton_address() {
        let client = TonClient::mock_with_get("", b"");

        for token_id in ["usdt", "EQinvalid", TRON_USDT_TOKEN_ID] {
            assert!(!client.get_is_token_address(token_id), "{token_id}");
        }
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use crate::provider::testkit::*;
    use chain_traits::ChainToken;
    use primitives::asset_constants::TON_DUST_TOKEN_ID;

    #[tokio::test]
    async fn test_ton_get_token_data() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ton_test_client();
        let token_data = client.get_token_data("EQACLXDwit01stiqK9FvYiJo15luVzfD5zU8uwDSq6JXxbP8".to_string()).await?;

        assert_eq!(token_data.name, "Spintria");
        assert_eq!(token_data.symbol, "SP");
        assert_eq!(token_data.decimals, 8);

        Ok(())
    }

    #[tokio::test]
    async fn test_ton_get_token_data_indexed_metadata() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ton_test_client();
        let token_data = client.get_token_data(TON_DUST_TOKEN_ID.to_string()).await?;

        assert_eq!(token_data.name, "DeDust");
        assert_eq!(token_data.symbol, "DUST");
        assert_eq!(token_data.decimals, 9);

        Ok(())
    }
}
