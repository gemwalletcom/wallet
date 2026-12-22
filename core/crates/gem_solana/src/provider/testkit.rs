#[cfg(all(test, feature = "chain_integration_tests"))]
use crate::rpc::{SolanaClient, SolanaProvider};
#[cfg(all(test, feature = "chain_integration_tests"))]
use gem_jsonrpc::JsonRpcClient;
#[cfg(all(test, feature = "chain_integration_tests"))]
use gem_reqwest::ReqwestClient;
#[cfg(all(test, feature = "chain_integration_tests"))]
use settings::testkit::get_test_settings;

#[cfg(all(test, feature = "chain_integration_tests"))]
pub const TEST_EMPTY_ADDRESS: &str = "EniLGJRPvjbD51z5r59HRN4XoeMmRC4zMtHNHBKi1sFA";
#[cfg(test)]
pub const TEST_TRANSACTION_ID: &str = "4dHnggcXjvmMJY2J6iGqse12PeCYQzuTySgwJa36K8MuntmwNrCNztvYRX5ZGpQXzKjaf7g5vaZM7LTuXLNbi2Zx";

#[cfg(all(test, feature = "chain_integration_tests"))]
pub fn create_solana_test_client() -> SolanaProvider<ReqwestClient> {
    let settings = get_test_settings();
    SolanaProvider::new(SolanaClient::new(JsonRpcClient::new(ReqwestClient::new_test_client(settings.chains.solana.url))))
}

#[cfg(all(test, feature = "rpc"))]
pub fn map_reverted_transaction(transaction: crate::models::SingleTransaction) -> Option<primitives::Transaction> {
    use crate::models::BlockTransaction;

    let mut meta = transaction.meta;
    meta.err = Some(serde_json::json!({ "InstructionError": [0, { "Custom": 1 }] }));
    meta.post_balances.clone_from(&meta.pre_balances);
    meta.post_token_balances.clone_from(&meta.pre_token_balances);
    super::transaction_mapper::map_transaction(&BlockTransaction { meta, transaction: transaction.transaction }, transaction.block_time, transaction.slot)
}
