#[cfg(all(test, feature = "chain_integration_tests"))]
use std::sync::Arc;

#[cfg(all(test, feature = "chain_integration_tests"))]
use crate::rpc::{SuiClient, SuiIndexer, SuiProvider};
#[cfg(all(test, feature = "chain_integration_tests"))]
use gem_reqwest::{ReqwestClient, ReqwestGrpcTransport};
#[cfg(all(test, feature = "chain_integration_tests"))]
use primitives::asset_constants::SUI_USDC_TOKEN_ID;
#[cfg(all(test, feature = "chain_integration_tests"))]
use settings::testkit::get_test_settings;

#[cfg(test)]
pub const TEST_ADDRESS: &str = "0x93f65b8c16c263343bbf66cf9f8eef69cb1dbc92d13f0c331b0dcaeb76b4aab6";
#[cfg(test)]
pub const TEST_ADDRESS_EMPTY: &str = "0x180c5478e639770c4424bfbcd4208d8d61f4e52518c76c5ea1ed05b418380457";

#[cfg(all(test, feature = "chain_integration_tests"))]
pub const TEST_ADDRESS_WITH_ALIASES: &str = "0x434d9c12d07efd2910ba16f0afe5a9cc40dd4a8c6ba9a96ee10b900682e789df";

#[cfg(all(test, feature = "chain_integration_tests"))]
pub const TEST_ADDRESS_SMALL_GAS_BALANCE: &str = "0xd785c9bac14ac9bc30dd2fdba37d65ba72409b8ba13fa1f1e81b2b122d1af2d6";

#[cfg(all(test, feature = "chain_integration_tests"))]
pub const TEST_TOKEN_ADDRESS: &str = SUI_USDC_TOKEN_ID;

#[cfg(test)]
pub const TEST_TRANSACTION_ID: &str = "CJ16PEqq49KFp758iEVwxEkd3CwP7zDfqGYLuLuu9Z63";

#[cfg(all(test, feature = "chain_integration_tests"))]
pub fn create_sui_test_client() -> SuiProvider {
    let settings = get_test_settings();
    SuiProvider::new(
        SuiClient::new_with_transport(settings.chains.sui.url, Arc::new(ReqwestGrpcTransport::new())),
        Box::new(SuiIndexer::new(ReqwestClient::new(settings.indexer.sui.url, gem_reqwest::reqwest_client()))),
    )
}
