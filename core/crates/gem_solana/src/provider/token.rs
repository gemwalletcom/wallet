use async_trait::async_trait;
use chain_traits::ChainToken;
use gem_encoding::decode_base58;
use std::{error::Error, str::FromStr};

use gem_client::Client;
use primitives::{Asset, AssetType};

use crate::{
    Pubkey, get_token_program_id_by_address,
    metaplex::metadata::Metadata,
    models::Extension,
    provider::token_mapper::{map_metaplex_metadata, map_token_data_metaplex, map_token_data_spl_token_2022},
    rpc::{SolanaClient, SolanaProvider},
};

#[async_trait]
impl<C: Client + Clone> ChainToken for SolanaProvider<C> {
    async fn get_token_data(&self, token_id: String) -> Result<Asset, Box<dyn Error + Sync + Send>> {
        let token_info_result = self.get_token_mint_info(&token_id).await?;
        let token_info = token_info_result.info();
        let asset_type = asset_type_for_owner_program(&token_info_result.value.owner)?;

        if asset_type == AssetType::SPL2022
            && let Some(extensions) = &token_info.extensions
        {
            for ext in extensions {
                if let Extension::TokenMetadata(_token_metadata) = ext {
                    return map_token_data_spl_token_2022(self.get_chain(), token_id, &token_info);
                }
            }
        }

        let metadata = self.get_metaplex_metadata(&token_id).await?;
        map_token_data_metaplex(self.get_chain(), token_id, &token_info, &metadata, asset_type)
    }

    fn get_is_token_address(&self, token_id: &str) -> bool {
        token_id.len() >= 40 && token_id.len() <= 60 && decode_base58(token_id).is_ok()
    }
}

impl<C: Client + Clone> SolanaClient<C> {
    pub(super) async fn get_metaplex_metadata(&self, token_mint: &str) -> Result<Metadata, Box<dyn Error + Send + Sync>> {
        let pubkey = Pubkey::from_str(token_mint)?;
        let metadata_address = Metadata::find_pda(pubkey).ok_or("metadata program account not found")?.0.to_string();
        map_metaplex_metadata(self.get_account_info_base64(&metadata_address).await?)
    }
}

fn asset_type_for_owner_program(owner: &str) -> Result<AssetType, Box<dyn Error + Sync + Send>> {
    get_token_program_id_by_address(owner)
        .map(|program| program.asset_type())
        .ok_or_else(|| format!("unsupported Solana token owner program: {owner}").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TOKEN_PROGRAM, TOKEN_PROGRAM_2022};

    #[test]
    fn test_asset_type_for_owner_program() {
        assert_eq!(asset_type_for_owner_program(TOKEN_PROGRAM).unwrap(), AssetType::SPL);
        assert_eq!(asset_type_for_owner_program(TOKEN_PROGRAM_2022).unwrap(), AssetType::SPL2022);
        assert_eq!(asset_type_for_owner_program("unsupported").unwrap_err().to_string(), "unsupported Solana token owner program: unsupported");
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::{PYUSD_TOKEN_MINT, USDC_TOKEN_MINT, provider::testkit::create_solana_test_client};
    use primitives::{AssetType, Chain};

    #[tokio::test]
    async fn test_solana_get_token_data_usdc_spl_token() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_solana_test_client();
        let usdc_mint = USDC_TOKEN_MINT.to_string();

        let asset = client.get_token_data(usdc_mint.clone()).await?;

        assert_eq!(asset.chain(), Chain::Solana);
        assert_eq!(asset.token_id(), Some(usdc_mint.as_str()));
        assert_eq!(asset.symbol, "USDC");
        assert_eq!(asset.name, "USD Coin");
        assert_eq!(asset.decimals, 6);
        assert_eq!(asset.asset_type, AssetType::SPL);

        Ok(())
    }

    #[tokio::test]
    async fn test_solana_get_token_data_spl_token_2022() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_solana_test_client();
        let spl2022_mint = PYUSD_TOKEN_MINT.to_string();

        let asset = client.get_token_data(spl2022_mint.clone()).await?;

        assert_eq!(asset.chain(), Chain::Solana);
        assert_eq!(asset.token_id(), Some(spl2022_mint.as_str()));
        assert_eq!(asset.symbol, "PYUSD");
        assert_eq!(asset.name, "PayPal USD");
        assert_eq!(asset.decimals, 6);
        assert_eq!(asset.asset_type, AssetType::SPL2022);

        Ok(())
    }
}
