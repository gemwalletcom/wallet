use std::{
    fmt::Display,
    future::Future,
    time::{Duration, Instant},
};

use primitives::{NodeSyncStatus, TransactionIdRequest};

use super::{NodeCheckReport, NodeCheckRequest, NodeCheckResult, NodeCheckStatus};

use crate::{ChainBalances, ChainBlockTransactions, ChainProvider, ChainState, ChainTransaction};

const MAX_RESULT_LENGTH: usize = 128;
const PARSER_TIP_OFFSET: u64 = 1;
const PARSER_BLOCK_OFFSET: u64 = 10;

pub(crate) async fn check_node<T>(state: &T, request: &NodeCheckRequest, status: &NodeSyncStatus, status_latency: Duration) -> NodeCheckReport
where
    T: ChainBalances + ChainBlockTransactions + ChainProvider + ChainState + ChainTransaction + ?Sized,
{
    let chain = state.get_chain();
    let recorder = record_node_state(state, status, status_latency, Some(chain.network_id()), NodeCheckRecorder::default(), "chain_id", "latest_block_number").await;
    if recorder.has_failed() {
        return recorder.finish();
    }
    let probe = request.wallet();
    let recorder = record_wallet(state, &probe.address, probe.transaction_id.as_deref(), recorder).await;
    let recorder = state.record_chain_checks(&probe.address, recorder).await;
    let recorder = match request {
        NodeCheckRequest::Parser(_) => record_parser_blocks(state, recorder).await,
        NodeCheckRequest::Wallet(_) => recorder,
    };
    recorder.finish()
}

#[derive(Default)]
pub struct NodeCheckRecorder {
    checks: Vec<NodeCheckResult>,
    block_number: Option<u64>,
}

impl NodeCheckRecorder {
    pub fn record<T: Display, E: Display>(self, method: &str, result: Result<T, E>) -> Self {
        self.record_value_with_latency(method, result, Duration::ZERO).0
    }

    pub async fn record_timed<T: Display, E: Display, F: Future<Output = Result<T, E>>>(self, method: &str, future: F) -> Self {
        self.record_value_timed(method, future).await.0
    }

    pub async fn record_value_timed<T: Display, E: Display, F: Future<Output = Result<T, E>>>(self, method: &str, future: F) -> (Self, Option<T>) {
        let started = Instant::now();
        let result = future.await;
        self.record_value_with_latency(method, result, started.elapsed())
    }

    pub async fn record_available_timed<T, E: Display, F: Future<Output = Result<T, E>>>(self, method: &str, future: F) -> Self {
        let started = Instant::now();
        let result = future.await;
        self.record_result(method, result.map(|value| (value, "available".to_string())), started.elapsed()).0
    }

    pub async fn record_optional_available_timed<T, E: Display, F: Future<Output = Result<T, E>>>(self, method: &str, future: F) -> Self {
        let started = Instant::now();
        let result = future.await;
        self.record_optional_available_with_latency(method, result, started.elapsed())
    }

    pub async fn record_optional_timed<T: Display, E: Display, F: Future<Output = Result<T, E>>>(self, method: &str, future: F) -> Self {
        let started = Instant::now();
        let status = match future.await {
            Ok(value) => NodeCheckStatus::Passed { result: format_result(&value) },
            Err(error) => NodeCheckStatus::Warning { warning: error.to_string() },
        };
        self.record_status(method, status, started.elapsed())
    }

    fn record_optional_available_with_latency<T, E: Display>(self, method: &str, result: Result<T, E>, latency: Duration) -> Self {
        let status = match result {
            Ok(_) => NodeCheckStatus::Passed { result: "available".to_string() },
            Err(error) => NodeCheckStatus::Warning { warning: error.to_string() },
        };
        self.record_status(method, status, latency)
    }

    fn has_failed(&self) -> bool {
        self.checks.iter().any(|result| matches!(result.status, NodeCheckStatus::Failed { .. }))
    }

    fn finish(self) -> NodeCheckReport {
        NodeCheckReport { checks: self.checks }
    }

    fn record_value_with_latency<T: Display, E: Display>(self, method: &str, result: Result<T, E>, latency: Duration) -> (Self, Option<T>) {
        self.record_result(
            method,
            result.map(|value| {
                let result = format_result(&value);
                (value, result)
            }),
            latency,
        )
    }

    fn record_result<T, E: Display>(self, method: &str, result: Result<(T, String), E>, latency: Duration) -> (Self, Option<T>) {
        let (status, value) = match result {
            Ok((value, result)) => (NodeCheckStatus::Passed { result }, Some(value)),
            Err(error) => (NodeCheckStatus::Failed { error: error.to_string() }, None),
        };
        (self.record_status(method, status, latency), value)
    }

    fn record_status(mut self, method: &str, status: NodeCheckStatus, latency: Duration) -> Self {
        self.checks.push(NodeCheckResult::new(method, status, latency));
        self
    }
}

fn format_result(value: &impl Display) -> String {
    let result = value.to_string();
    if result.len() > MAX_RESULT_LENGTH { "available".to_string() } else { result }
}

pub trait ChainNodeStatus: ChainBlockTransactions + ChainState {
    fn get_node_status(&self, request: &NodeCheckRequest, status: &NodeSyncStatus, status_latency: Duration) -> impl Future<Output = NodeCheckReport> + Send {
        async move {
            let recorder = self.get_node_basic_status(status, status_latency, NodeCheckRecorder::default()).await;
            if recorder.has_failed() {
                return recorder.finish();
            }
            let Some(block_number) = recorder.block_number else {
                return recorder.finish();
            };

            let probe = request.wallet();
            let recorder = self.get_node_wallet_status(&probe.address, probe.transaction_id.as_deref(), block_number, recorder).await;
            let recorder = match request {
                NodeCheckRequest::Parser(_) => record_parser_blocks(self, recorder).await,
                NodeCheckRequest::Wallet(_) => recorder,
            };
            recorder.finish()
        }
    }

    fn get_node_basic_status(&self, status: &NodeSyncStatus, status_latency: Duration, recorder: NodeCheckRecorder) -> impl Future<Output = NodeCheckRecorder> + Send;

    fn get_node_wallet_status(&self, address: &str, transaction_id: Option<&str>, block_number: u64, recorder: NodeCheckRecorder) -> impl Future<Output = NodeCheckRecorder> + Send;
}

async fn record_wallet<T>(state: &T, address: &str, transaction_id: Option<&str>, recorder: NodeCheckRecorder) -> NodeCheckRecorder
where
    T: ChainBalances + ChainProvider + ChainTransaction + ?Sized,
{
    let recorder = recorder.record_available_timed("balance", state.get_balance_coin(address.to_string())).await;

    match transaction_id {
        Some(transaction_id) => {
            recorder
                .record_available_timed("transaction", async {
                    state
                        .get_transaction_by_hash(TransactionIdRequest::new(state.get_chain(), transaction_id.to_string(), None))
                        .await
                        .and_then(|transaction| transaction.ok_or_else(|| "returned null".into()))
                })
                .await
        }
        None => recorder,
    }
}

async fn record_parser_blocks<T: ChainBlockTransactions + ?Sized>(state: &T, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
    let Some(latest_block) = recorder.block_number else {
        return recorder;
    };

    let tip_block = latest_block.saturating_sub(PARSER_TIP_OFFSET);
    let recorder = recorder
        .record_timed("block_transactions_latest", async { state.get_transactions_by_block(tip_block).await.map(|transactions| transactions.len()) })
        .await;
    let stable_block = latest_block.saturating_sub(PARSER_BLOCK_OFFSET);
    recorder
        .record_timed("block_transactions", async { state.get_transactions_by_block(stable_block).await.map(|transactions| transactions.len()) })
        .await
}

pub async fn record_node_state<T: ChainState + ?Sized>(
    state: &T,
    status: &NodeSyncStatus,
    status_latency: Duration,
    expected_chain_id: Option<&str>,
    recorder: NodeCheckRecorder,
    chain_id_method: &str,
    block_number_method: &str,
) -> NodeCheckRecorder {
    let started = Instant::now();
    let chain_id = state.get_chain_id().await.map_err(|error| error.to_string()).and_then(|chain_id| match (chain_id, expected_chain_id) {
        (Some(chain_id), Some(expected)) if chain_id != expected => Err(format!("expected {expected}, received {chain_id}")),
        (chain_id, _) => Ok(chain_id),
    });
    let recorder = match chain_id.transpose() {
        Some(chain_id) => recorder.record_value_with_latency(chain_id_method, chain_id, started.elapsed()).0,
        None => recorder,
    };
    if recorder.has_failed() {
        return recorder;
    }

    let (block_number, latency) = match status.current_block_number.or(status.latest_block_number) {
        Some(block_number) => (Ok(block_number), status_latency),
        None => {
            let started = Instant::now();
            (state.get_block_latest_number().await.map_err(|error| error.to_string()), started.elapsed())
        }
    };
    let block_number = block_number.and_then(|block_number| if block_number > 0 { Ok(block_number) } else { Err("received zero".to_string()) });
    let (recorder, block_number) = recorder.record_value_with_latency(block_number_method, block_number, latency);
    NodeCheckRecorder { block_number, ..recorder }
}

#[cfg(test)]
mod tests {
    use std::{
        error::Error,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use primitives::{AssetBalance, Chain, Transaction};

    use super::*;
    use crate::node_check::WalletProbe;
    use crate::{ChainBalances, ChainBlockTransactions, ChainProvider, ChainTransaction};
    use async_trait::async_trait;

    #[derive(Default)]
    struct TestState {
        chain_id: Option<&'static str>,
        latest_block_calls: AtomicUsize,
        balance_calls: AtomicUsize,
        transaction_calls: AtomicUsize,
        block_transaction_calls: AtomicUsize,
    }

    impl ChainProvider for TestState {
        fn get_chain(&self) -> Chain {
            Chain::Ethereum
        }
    }

    #[async_trait]
    impl ChainBalances for TestState {
        async fn get_balance_coin(&self, _address: String) -> Result<AssetBalance, Box<dyn Error + Sync + Send>> {
            self.balance_calls.fetch_add(1, Ordering::Relaxed);
            Err("balance unavailable".into())
        }
    }

    #[async_trait]
    impl ChainTransaction for TestState {
        async fn get_transaction_by_hash(&self, _request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn Error + Sync + Send>> {
            self.transaction_calls.fetch_add(1, Ordering::Relaxed);
            Ok(None)
        }
    }

    #[async_trait]
    impl ChainBlockTransactions for TestState {
        async fn get_transactions_by_block(&self, block: u64) -> Result<Vec<Transaction>, Box<dyn Error + Sync + Send>> {
            let call = self.block_transaction_calls.fetch_add(1, Ordering::Relaxed);
            assert_eq!(block, if call == 0 { 99 } else { 90 });
            Ok(Vec::new())
        }
    }

    #[async_trait]
    impl ChainState for TestState {
        async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Sync + Send>> {
            Ok(Some(self.chain_id.unwrap_or(Chain::Ethereum.network_id()).to_string()))
        }

        async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Sync + Send>> {
            self.latest_block_calls.fetch_add(1, Ordering::Relaxed);
            Ok(100)
        }

        async fn record_chain_checks(&self, address: &str, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
            recorder.record("chain_check", Ok::<_, &str>(address))
        }
    }

    fn probe(transaction_id: Option<&str>) -> WalletProbe {
        WalletProbe {
            address: "address".to_string(),
            transaction_id: transaction_id.map(str::to_string),
        }
    }

    #[test]
    fn test_parser_profile_checks_wallet_and_block_transactions() {
        let state = TestState::default();
        let report = futures::executor::block_on(check_node(&state, &NodeCheckRequest::Parser(probe(Some("transaction"))), &NodeSyncStatus::in_sync(), Duration::ZERO));

        assert_eq!(report.get("balance").map(|result| &result.status), Some(&NodeCheckStatus::Failed { error: "balance unavailable".to_string() }));
        assert_eq!(report.get("block_transactions").map(|result| &result.status), Some(&NodeCheckStatus::Passed { result: "0".to_string() }));
        assert_eq!(report.get("block_transactions_latest").map(|result| &result.status), Some(&NodeCheckStatus::Passed { result: "0".to_string() }));
        assert_eq!(report.checks.len(), 7);
        assert_eq!(state.latest_block_calls.load(Ordering::Relaxed), 1);
        assert_eq!(state.balance_calls.load(Ordering::Relaxed), 1);
        assert_eq!(state.transaction_calls.load(Ordering::Relaxed), 1);
        assert_eq!(state.block_transaction_calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn test_check_node_chain_id() {
        let state = TestState {
            chain_id: Some("56"),
            ..TestState::default()
        };
        let report = futures::executor::block_on(check_node(&state, &NodeCheckRequest::Wallet(probe(Some("transaction"))), &NodeSyncStatus::in_sync(), Duration::ZERO));

        assert_eq!(
            report.get("chain_id").map(|result| &result.status),
            Some(&NodeCheckStatus::Failed {
                error: "expected 1, received 56".to_string()
            })
        );
        assert_eq!(report.checks.len(), 1);
        assert_eq!(state.latest_block_calls.load(Ordering::Relaxed), 0);
        assert_eq!(state.balance_calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn records_node_status_latency() {
        let state = TestState::default();
        let status_latency = Duration::from_millis(42);
        let report = futures::executor::block_on(check_node(&state, &NodeCheckRequest::Wallet(probe(None)), &NodeSyncStatus::synced(100), status_latency));

        assert_eq!(report.get("latest_block_number").unwrap().latency_ms, 42);
        assert_eq!(state.latest_block_calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn test_wallet_profile_runs_configured_checks() {
        let state = TestState::default();
        let request = NodeCheckRequest::Wallet(probe(Some("transaction")));
        let report = futures::executor::block_on(check_node(&state, &request, &NodeSyncStatus::in_sync(), Duration::ZERO));

        assert_eq!(report.get("balance").map(|result| &result.status), Some(&NodeCheckStatus::Failed { error: "balance unavailable".to_string() }));
        assert_eq!(report.get("transaction").map(|result| &result.status), Some(&NodeCheckStatus::Failed { error: "returned null".to_string() }));
        assert_eq!(report.get("chain_check").map(|result| &result.status), Some(&NodeCheckStatus::Passed { result: "address".to_string() }));
        assert_eq!(state.balance_calls.load(Ordering::Relaxed), 1);
        assert_eq!(state.transaction_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_wallet_profile_without_transaction_checks_balance() {
        let state = TestState::default();
        let request = NodeCheckRequest::Wallet(probe(None));
        let report = futures::executor::block_on(check_node(&state, &request, &NodeSyncStatus::in_sync(), Duration::ZERO));

        assert!(!report.is_healthy());
        assert_eq!(report.checks.len(), 4);
        assert_eq!(state.balance_calls.load(Ordering::Relaxed), 1);
        assert_eq!(state.transaction_calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn hides_large_results() {
        let recorder = NodeCheckRecorder::default();
        let value = "x".repeat(MAX_RESULT_LENGTH + 1);
        let result: Result<String, &str> = Ok(value.clone());

        let (recorder, recorded) = futures::executor::block_on(recorder.record_value_timed("method", async { result }));
        assert_eq!(recorded, Some(value));
        assert_eq!(recorder.finish().get("method").map(|result| result.status.clone()), Some(NodeCheckStatus::Passed { result: "available".to_string() }));
    }

    #[test]
    fn records_optional_failure_as_warning() {
        let result: Result<(), &str> = Err("method not found");
        let recorder = futures::executor::block_on(NodeCheckRecorder::default().record_optional_available_timed("method", async { result }));

        assert_eq!(recorder.finish().get("method").map(|result| result.status.clone()), Some(NodeCheckStatus::Warning { warning: "method not found".to_string() }));
    }

    #[test]
    fn records_optional_timed_result() {
        let recorder = futures::executor::block_on(NodeCheckRecorder::default().record_optional_timed("method", async { Ok::<_, &str>("block 42") }));

        assert_eq!(recorder.finish().get("method").unwrap().status, NodeCheckStatus::Passed { result: "block 42".to_string() });
    }

    #[test]
    fn preserves_recording_order() {
        let report = NodeCheckRecorder::default()
            .record("second_alphabetically", Ok::<_, &str>("available"))
            .record("first_alphabetically", Ok::<_, &str>("available"))
            .finish();

        assert_eq!(report.checks.iter().map(|result| result.method.as_str()).collect::<Vec<_>>(), ["second_alphabetically", "first_alphabetically"]);
    }
}
