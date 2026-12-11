#[cfg(all(test, feature = "chain_integration_tests"))]
use crate::rpc::{NearClient, NearIndexer, NearProvider};
#[cfg(all(test, feature = "chain_integration_tests"))]
use gem_jsonrpc::client::JsonRpcClient;
#[cfg(all(test, feature = "chain_integration_tests"))]
use gem_reqwest::ReqwestClient;
#[cfg(all(test, feature = "chain_integration_tests"))]
use settings::testkit::get_test_settings;

pub const TEST_ADDRESS: &str = "75b4f90dc729b28ce1a3d44b2c96b3943136f1d7ced0b5df1fc23662439e3e3c";
pub const TEST_EXTERNALLY_CONTROLLED_ADDRESS: &str = "5510e2b44cae6eb807e3e0e45d579dda058c274abcba15e5cb84636f5d1ee412";
#[cfg(test)]
pub const TEST_ML_DSA_ACCESS_KEY: &str = "ml-dsa-65-hash:9vwLPu52AWDLcuTv6NJrTudA6yAfUYQjScU5123i2pkr";
#[cfg(all(test, feature = "chain_integration_tests"))]
pub const TEST_HISTORY_ADDRESS: &str = "root.near";

#[cfg(all(test, feature = "chain_integration_tests"))]
pub fn create_near_test_client() -> NearProvider<ReqwestClient> {
    let settings = get_test_settings();
    let url = settings.chains.near.url;
    let client = ReqwestClient::new(String::new(), gem_reqwest::reqwest_client());
    NearProvider::new(
        NearClient::new(JsonRpcClient::new(client.clone().with_base_url(url))),
        Box::new(NearIndexer::new(
            client.clone().with_base_url(settings.indexer.fastnear.transfers.remote_provider_config().url),
            client.with_base_url(settings.indexer.fastnear.tx.remote_provider_config().url),
        )),
    )
}
