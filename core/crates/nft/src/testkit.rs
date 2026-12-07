#![cfg(any(test, feature = "nft_integration_tests"))]

#[cfg(feature = "nft_integration_tests")]
use std::collections::HashMap;

#[cfg(feature = "nft_integration_tests")]
use gem_client::RemoteProviderConfig;
#[cfg(feature = "nft_integration_tests")]
use gem_reqwest::ReqwestClient;
#[cfg(feature = "nft_integration_tests")]
use primitives::EVMChain;
#[cfg(feature = "nft_integration_tests")]
use settings::testkit::get_test_settings;

#[cfg(feature = "nft_integration_tests")]
use crate::NFTChain;
#[cfg(feature = "nft_integration_tests")]
use crate::factory::NFTProviderFactory;
#[cfg(feature = "nft_integration_tests")]
use crate::providers::magiceden::solana::client::MagicEdenSolanaClient;
#[cfg(feature = "nft_integration_tests")]
use crate::providers::opensea::client::OpenSeaClient;
#[cfg(feature = "nft_integration_tests")]
use crate::providers::{AlchemyProvider, BlockscoutProvider};

pub const TEST_ETHEREUM_ADDRESS: &str = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045";
pub const TEST_ETHEREUM_CONTRACT_ADDRESS: &str = "0xBC4CA0EdA7647A8aB7C2061c2E118A18a936f13D";
pub const TEST_SOLANA_ADDRESS: &str = "8wytzyCBXco7yqgrLDiecpEt452MSuNWRe7xsLgAAX1H";
pub const TEST_SOLANA_COLLECTION: &str = "okay_bears";
pub const TEST_SOLANA_COLLECTION_POOKS: &str = "pooks";
pub const TEST_SOLANA_TOKEN_ID: &str = "HP82kPNXnQcozjDrV4dLYfV6wwABQDMVPJXezDbZXHEy";
pub const TEST_BSC_ADDRESS: &str = "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4";
pub const TEST_BSC_COLLECTION: &str = "0x6dfbb01ecb7991366cd8acc4d18dcc67bbe345ba";
pub const TEST_ARC_ADDRESS: &str = "0xC7c471de97fcEa3d0C38e1D2849C78Aaa544529A";
pub const TEST_ARC_COLLECTION: &str = "0xB856127c2371B396f92993814d8F64c3204911dE";

#[cfg(feature = "nft_integration_tests")]
fn provider_client_with_header(config: RemoteProviderConfig, header: (&str, String)) -> ReqwestClient {
    ReqwestClient::new(config.url, gem_reqwest::reqwest_client()).with_default_headers(HashMap::from([(header.0.to_string(), header.1)]))
}

#[cfg(feature = "nft_integration_tests")]
pub fn create_opensea_test_client() -> OpenSeaClient<ReqwestClient> {
    let settings = get_test_settings();
    let config = crate::NFTProviderConfig::from_settings(&settings);
    let key = config.opensea.key.clone();
    let client = provider_client_with_header(config.opensea, ("x-api-key", key));
    OpenSeaClient::new(client)
}

#[cfg(feature = "nft_integration_tests")]
pub fn create_magiceden_solana_test_client() -> MagicEdenSolanaClient<ReqwestClient> {
    let settings = get_test_settings();
    let config = crate::NFTProviderConfig::from_settings(&settings);
    let key = format!("Bearer {}", config.magiceden.key);
    let client = provider_client_with_header(config.magiceden, ("Authorization", key));
    MagicEdenSolanaClient::new(client)
}

#[cfg(feature = "nft_integration_tests")]
pub fn create_alchemy_test_client() -> AlchemyProvider<ReqwestClient> {
    let settings = get_test_settings();
    let config = crate::NFTProviderConfig::from_settings(&settings);
    NFTProviderFactory::alchemy_provider(&config.alchemy, &ReqwestClient::new(String::new(), gem_reqwest::reqwest_client()), NFTChain::SmartChain)
}

#[cfg(feature = "nft_integration_tests")]
pub fn create_blockscout_test_client() -> BlockscoutProvider<ReqwestClient> {
    let settings = get_test_settings();
    let config = crate::NFTProviderConfig::from_settings(&settings);
    let client = ReqwestClient::new(config.blockscout.url, gem_reqwest::reqwest_client());
    BlockscoutProvider::new(blockscout::Client::new(client, EVMChain::Arc.chain_id(), config.blockscout.key), NFTChain::Arc)
}

impl crate::config::OffchainClientConfig {
    pub(crate) fn mock() -> Self {
        Self {
            timeout: std::time::Duration::from_secs(5),
            concurrency: 8,
            limit: 1_048_576,
        }
    }
}
