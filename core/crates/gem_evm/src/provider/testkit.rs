#[cfg(all(test, feature = "chain_integration_tests"))]
use std::{collections::HashMap, sync::Arc};

#[cfg(all(test, feature = "chain_integration_tests"))]
use crate::{
    ether_conv,
    rpc::{EVMAssetBalanceProvider, EVMIndexer, EVMTransactionsByAddressProvider, EthereumClient, EthereumProvider, EtherscanClients},
};
#[cfg(all(test, feature = "chain_integration_tests"))]
use alchemy::{AlchemyApi, alchemy_url};
#[cfg(all(test, feature = "chain_integration_tests"))]
use gem_jsonrpc::JsonRpcClient;
#[cfg(all(test, feature = "chain_integration_tests"))]
use gem_reqwest::ReqwestClient;
#[cfg(all(test, feature = "chain_integration_tests"))]
use primitives::{EVMChain, FeeRate};
#[cfg(all(test, feature = "chain_integration_tests"))]
use settings::testkit::get_test_settings;

pub use crate::testkit::{TEST_ADDRESS, TEST_TRANSACTION_ID, TOKEN_DAI_ADDRESS, TOKEN_USDC_ADDRESS};

#[cfg(all(test, feature = "chain_integration_tests"))]
fn build_test_client(chain: EVMChain, rpc_url: &str) -> EthereumProvider<ReqwestClient> {
    let client = ReqwestClient::new_test_client(rpc_url.to_string());
    EthereumProvider::new_rpc_only(EthereumClient::new(JsonRpcClient::new(client), chain))
}

#[cfg(all(test, feature = "chain_integration_tests"))]
fn build_test_indexer(chain: EVMChain, rpc_url: &str) -> Arc<EVMIndexer<ReqwestClient>> {
    let settings = get_test_settings();
    let client = ReqwestClient::new_test_client(rpc_url.to_string());
    Arc::new(
        EVMIndexer::for_chain(
            client
                .clone()
                .with_base_url(alchemy_url(chain.to_chain(), &settings.indexer.alchemy.url, AlchemyApi::JsonRpc))
                .with_default_headers(HashMap::from([("Authorization".to_string(), format!("Bearer {}", settings.indexer.alchemy.key.secret))])),
            client.clone().with_base_url(format!("{}/{}", settings.indexer.ankr.url, settings.indexer.ankr.key.secret)),
            client.clone().with_base_url(settings.indexer.blockscout.remote_provider_config().url),
            settings.indexer.blockscout.key.secret,
            EtherscanClients::new(
                client.clone().with_base_url(settings.indexer.etherscan.remote_provider_config().url),
                Some(settings.indexer.etherscan.key.secret).filter(|key| !key.is_empty()),
                client.with_base_url(settings.indexer.zksync.remote_provider_config().url),
            ),
            chain,
        )
        .unwrap(),
    )
}

#[cfg(all(test, feature = "chain_integration_tests"))]
pub fn create_ethereum_test_client() -> EthereumProvider<ReqwestClient> {
    let settings = get_test_settings();
    build_test_client(EVMChain::Ethereum, &settings.chains.ethereum.url)
}

#[cfg(all(test, feature = "chain_integration_tests"))]
pub fn create_ethereum_test_transactions_by_address_provider() -> EVMTransactionsByAddressProvider<ReqwestClient> {
    let settings = get_test_settings();
    EVMTransactionsByAddressProvider::new(build_test_indexer(EVMChain::Ethereum, &settings.chains.ethereum.url))
}

#[cfg(all(test, feature = "chain_integration_tests"))]
pub fn create_ethereum_test_asset_balance_provider() -> EVMAssetBalanceProvider<ReqwestClient> {
    let settings = get_test_settings();
    EVMAssetBalanceProvider::new(build_test_indexer(EVMChain::Ethereum, &settings.chains.ethereum.url))
}

#[cfg(all(test, feature = "chain_integration_tests"))]
pub fn create_smartchain_test_client() -> EthereumProvider<ReqwestClient> {
    let settings = get_test_settings();
    build_test_client(EVMChain::SmartChain, &settings.chains.smartchain.url)
}

#[cfg(all(test, feature = "chain_integration_tests"))]
pub fn create_arbitrum_test_client() -> EthereumProvider<ReqwestClient> {
    let settings = get_test_settings();
    build_test_client(EVMChain::Arbitrum, &settings.chains.arbitrum.url)
}

#[cfg(all(test, feature = "chain_integration_tests"))]
pub fn print_fee_rates(fee_rates: Vec<FeeRate>) {
    for fee_rate in &fee_rates {
        println!(
            "Fee rate: {:?} total: {}, gas_price: {}, priority_fee: {}",
            fee_rate.priority,
            ether_conv::EtherConv::to_gwei(&fee_rate.gas_price_type.total_fee()),
            ether_conv::EtherConv::to_gwei(&fee_rate.gas_price_type.gas_price()),
            ether_conv::EtherConv::to_gwei(&fee_rate.gas_price_type.priority_fee())
        );
    }
}
