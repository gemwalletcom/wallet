mod receipt_history;

use std::{error::Error, time::Duration};

use async_trait::async_trait;
use chain_traits::{
    BlockNotAvailable, ChainBalances, ChainState, ChainTraits, ChainTransactionLoad,
    node_check::{ChainNodeStatus, NodeCheckRecorder, NodeCheckReport, NodeCheckRequest, record_node_state},
};
use gem_client::Client;
use primitives::{Asset, NodeSyncStatus, TransactionInputType};
use serde_serializers::biguint_from_hex_str;

use crate::{
    jsonrpc::{BlockParameter, TransactionObject},
    method,
    rpc::EthereumProvider,
};
use receipt_history::{get_transaction, record_receipt_checks};

const BLOCK_RECEIPTS_TIP_OFFSET: u64 = 1;
const GET_TRANSACTION_PROBE_CHECK: &str = "eth_getTransactionByHash(probe)";

#[async_trait]
impl<C: Client + Clone> ChainTraits for EthereumProvider<C> {
    async fn check_node(&self, request: &NodeCheckRequest, status: &NodeSyncStatus, status_latency: Duration) -> NodeCheckReport {
        ChainNodeStatus::get_node_status(self, request, status, status_latency).await
    }
}

impl<C: Client + Clone> ChainNodeStatus for EthereumProvider<C> {
    async fn get_node_basic_status(&self, status: &NodeSyncStatus, status_latency: Duration, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        record_node_state(self, status, status_latency, Some(self.get_chain().network_id()), recorder, method::ETH_CHAIN_ID, method::ETH_GET_BLOCK_BY_NUMBER).await
    }

    async fn get_node_wallet_status(&self, address: &str, transaction_id: Option<&str>, block_number: u64, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        let recorder = recorder.record_timed(method::ETH_BLOCK_NUMBER, self.get_block_latest_number()).await;
        let recorder = recorder
            .record_timed(method::ETH_GET_BALANCE, async { self.get_balance_coin(address.to_string()).await.map(|result| result.balance.available) })
            .await;
        let recorder = recorder.record_timed(method::ETH_GET_TRANSACTION_COUNT, self.get_transaction_count(address)).await;
        let recorder = record_receipt_checks(self, recorder, block_number).await;
        let receipts_block = block_number.saturating_sub(BLOCK_RECEIPTS_TIP_OFFSET);
        let recorder = recorder
            .record_timed(method::ETH_GET_BLOCK_RECEIPTS, async {
                let receipts = self.get_block_receipts(BlockParameter::Number(receipts_block)).await?.ok_or(BlockNotAvailable(receipts_block))?;
                Ok::<_, Box<dyn Error + Send + Sync>>(receipts.len())
            })
            .await;
        let recorder = match transaction_id {
            Some(transaction_id) => recorder.record_optional_available_timed(GET_TRANSACTION_PROBE_CHECK, get_transaction(self, transaction_id)).await,
            None => recorder,
        };
        let recorder = recorder
            .record_available_timed(method::ETH_FEE_HISTORY, self.get_transaction_fee_rates(TransactionInputType::Transfer { asset: Asset::from_chain(self.get_chain()) }))
            .await;
        let recorder = recorder.record_timed(method::ETH_GAS_PRICE, async { biguint_from_hex_str(&self.get_gas_price().await?) }).await;
        let recorder = recorder.record_timed(method::ETH_GET_CODE, self.get_code(address)).await;
        let recorder = recorder.record_available_timed(method::ETH_CALL, self.eth_call(address, &[])).await;
        let recorder = match self.provider.node_check_method() {
            Some(method_name) => recorder.record_available_timed(method_name, self.provider.node_check_probe(address)).await,
            None => recorder,
        };
        let recorder = recorder.record_timed(method::ETH_ESTIMATE_GAS, self.estimate_gas(Some(address), address, None, Some("0x"))).await;
        if !self.chain.is_trace_call_supported() {
            return recorder;
        }

        let transaction = TransactionObject::new_call_with_from(address, address, Vec::new());
        recorder.record_optional_available_timed(method::TRACE_CALL, self.trace_call(&transaction)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::EthereumClient;
    use chain_traits::node_check::WalletProbe;
    use gem_jsonrpc::testkit::mock_jsonrpc_client;
    use primitives::EVMChain;
    use primitives::testkit::signer_mock::TEST_EVM_RECIPIENT;
    use serde_json::Value;

    #[tokio::test]
    async fn test_node_wallet_status_skips_unsupported_trace_call() {
        let client = mock_jsonrpc_client(|request_method, _| match request_method {
            method::TRACE_CALL => panic!("unexpected {request_method} request"),
            _ => Ok(Value::Null),
        });
        let provider = EthereumProvider::new_rpc_only(EthereumClient::new(client, EVMChain::Monad));

        let request = NodeCheckRequest::Wallet(WalletProbe {
            address: TEST_EVM_RECIPIENT.to_string(),
            transaction_id: None,
        });

        let report = provider.check_node(&request, &NodeSyncStatus::synced(1), Duration::ZERO).await;

        assert!(report.get(method::TRACE_CALL).is_none());
    }
}
