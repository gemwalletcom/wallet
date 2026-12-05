use gem_client::{ClientError, testkit::MockClient};
use gem_evm::rpc::EthereumClient;
use gem_jsonrpc::testkit::mock_jsonrpc_client;
use primitives::EVMChain;
use serde_json::Value;

use crate::MantleFeeCalculator;

impl MantleFeeCalculator<MockClient> {
    pub(crate) fn mock<F>(handler: F) -> Self
    where
        F: Fn(&str, &Value) -> Result<Value, ClientError> + Send + Sync + 'static,
    {
        MantleFeeCalculator::new(EthereumClient::new(mock_jsonrpc_client(handler), EVMChain::Mantle))
    }
}
