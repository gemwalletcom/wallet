use std::sync::Arc;
use std::time::SystemTime;

use futures::StreamExt;
use gem_tracing::error_with_fields;
use job_runner::{ShutdownReceiver, sleep_or_shutdown};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout_at};

use crate::check::{Attempt, Check, CheckRun, CheckState, Failure, FailureReason, StepRun};
use crate::client::CheckClient;
use crate::history::{self, Histories, History};
use crate::keys::CheckerKeys;
use crate::loader::{CheckerConfig, LogConfig};
use crate::step::{Accepted, Step};
use crate::variables::Variables;

pub trait CheckReporter: Send + Sync {
    fn report(&self, check: &Check, run: &CheckRun);
}

pub struct Checker {
    pub(crate) client: Arc<dyn CheckClient>,
    pub(crate) reporter: Arc<dyn CheckReporter>,
    pub(crate) keys: CheckerKeys,
    pub(crate) limit: Semaphore,
    pub(crate) log: LogConfig,
}

impl Checker {
    pub async fn run(config: CheckerConfig, keys: CheckerKeys, client: Arc<dyn CheckClient>, reporter: Arc<dyn CheckReporter>, shutdown: ShutdownReceiver) {
        let checker = Arc::new(Self {
            client,
            reporter,
            keys,
            limit: Semaphore::new(config.concurrency),
            log: config.log,
        });
        let path = &config.history.path;
        let mut loaded = history::load(path).unwrap_or_else(|error| {
            error_with_fields!("history not loaded", &error);
            Histories::new()
        });
        let mut checks = JoinSet::new();
        for check in config.checks {
            let history = loaded.remove(&check.id()).unwrap_or_default();
            checks.spawn(checker.clone().repeat(check, history, shutdown.clone()));
        }
        let mut histories = Histories::new();
        while let Some(result) = checks.join_next().await {
            match result {
                Ok((id, history)) => {
                    histories.insert(id, history);
                }
                Err(error) => error_with_fields!("check stopped", &error),
            }
        }
        if let Err(error) = history::save(path, &histories) {
            error_with_fields!("history not saved", &error);
        }
    }

    async fn repeat(self: Arc<Self>, check: Check, mut history: History, mut shutdown: ShutdownReceiver) -> (String, History) {
        loop {
            let run = tokio::select! {
                run = self.run_check(&check, &mut history) => run,
                _ = shutdown.changed() => break,
            };
            self.reporter.report(&check, &run);
            if sleep_or_shutdown(check.interval_after(run.state()), &shutdown).await {
                break;
            }
        }
        (check.id(), history)
    }

    async fn run_check(&self, check: &Check, history: &mut History) -> CheckRun {
        let mut run = CheckRun {
            attempts: vec![self.run_attempt(check, history).await],
        };
        while run.state() == CheckState::Failed && run.attempts.len() < check.retry.attempts.get() {
            sleep(check.retry.delay).await;
            run.attempts.push(self.run_attempt(check, history).await);
        }
        run
    }

    async fn run_attempt(&self, check: &Check, history: &mut History) -> Attempt {
        let _permit = self.limit.acquire().await;
        let mut saved = Variables::new();
        let mut steps = Vec::new();
        for step in &check.steps {
            let started = Instant::now();
            let result = self.run_step(step, &saved, started).await;
            let latency = started.elapsed();
            let (accepted, failure) = match result {
                Ok(accepted) => {
                    let failure = history.check(&step.record, &accepted.values, SystemTime::now()).err();
                    (accepted, failure)
                }
                Err(failure) => (Accepted::default(), Some(failure)),
            };
            let is_last = failure.is_some() || accepted.answer.is_some();
            saved.extend(accepted.saved);
            steps.push(StepRun {
                name: step.name.clone(),
                latency,
                answer: accepted.answer,
                values: accepted.values,
                failure: failure.map(|failure| self.report_failure(failure)),
            });
            if is_last {
                break;
            }
        }
        Attempt { steps }
    }

    fn report_failure(&self, failure: Failure) -> Failure {
        Failure {
            message: self.shorten(&failure.message),
            response: self.shorten(&failure.response),
            ..failure
        }
    }

    fn shorten(&self, text: &str) -> String {
        text.chars().take(self.log.length).collect()
    }

    async fn run_step(&self, step: &Step, saved: &Variables, started: Instant) -> Result<Accepted, Failure> {
        let request = step.request(saved, &self.keys).map_err(|error| Failure::new(FailureReason::Request, error.to_string()))?;
        let mut responses = self.client.send(request);
        let mut failure = None;
        loop {
            match timeout_at(started + step.timeout, responses.next()).await {
                Ok(Some(response)) => match step.accept(&response?, started.elapsed()) {
                    Ok(accepted) => return Ok(accepted),
                    Err(rejected) => failure = Some(rejected),
                },
                Ok(None) => return Err(failure.unwrap_or_else(|| Failure::new(FailureReason::Connection, "closed without a response"))),
                Err(_) => return Err(failure.unwrap_or_else(|| Failure::new(FailureReason::Timeout, format!("no response in {:?}", step.timeout)))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gem_auth::DeviceSignature;
    use gem_client::ClientError;
    use gem_derivation::derive_account_from_private_key;
    use gem_wallet_auth::verify_auth_signature;
    use primitives::testkit::signer_mock::TEST_PRIVATE_KEY;
    use primitives::testkit::temp_dir::TempDir;
    use primitives::{AuthMessage, Chain};
    use serde_json::{Value, json};
    use tokio::sync::watch;

    use super::*;
    use crate::loader::HistoryConfig;
    use crate::testkit::{MockCheckClient, MockCheckReporter, mock_response};

    #[tokio::test]
    async fn test_run_check_passes_saved_values_to_the_next_step() {
        let client = Arc::new(MockCheckClient::new([
            vec![Ok(mock_response(200, &json!({ "quotes": [{ "id": "q1", "amount": 5 }] })))],
            vec![Ok(mock_response(200, &json!({})))],
        ]));
        let check = Check::mock_with_steps(&[
            json!({ "url": "https://example.com/quotes", "save": { "id": "/quotes/0/id", "quote": "/quotes/0" } }),
            json!({ "method": "POST", "url": "https://example.com/quotes/${id}?fee=1", "body": { "quote": "${quote}" }, "sign": { "wallet": "wallet_1" } }),
        ]);

        let run = Checker::mock(client.clone()).run_check(&check, &mut History::default()).await;
        let requests = client.requests.lock().unwrap();
        let request = &requests[1];
        let signature = DeviceSignature::from_fields(|name| request.headers().get(name)?.to_str().ok()).unwrap();

        assert_eq!(run.state(), CheckState::Passed);
        assert_eq!(request.url().as_str(), "https://example.com/quotes/q1?fee=1");
        assert_eq!(serde_json::from_slice::<Value>(request.body().unwrap().as_bytes().unwrap()).unwrap(), json!({ "quote": { "id": "q1", "amount": 5 } }));
        assert_eq!(signature.wallet_id.as_deref(), Some("wallet_1"));
        assert!(signature.verify("POST", "/quotes/q1", Some("fee=1")));
    }

    #[tokio::test]
    async fn test_run_check_signs_a_saved_nonce_with_the_wallet_key() {
        for chain in [Chain::Ethereum, Chain::Bitcoin] {
            let client = Arc::new(MockCheckClient::new([vec![Ok(mock_response(200, &json!({ "id": "q1" })))], vec![Ok(mock_response(200, &json!({})))]]));
            let check = Check::mock_with_steps(&[
                json!({ "url": "https://example.com/quotes", "save": { "quote": "/id" } }),
                json!({ "method": "POST", "url": "https://example.com/url", "sign": { "auth": { "chain": chain, "nonce": "${quote}" } }, "body": { "signature": "${signature}" } }),
            ]);

            let run = Checker::mock(client.clone()).run_check(&check, &mut History::default()).await;
            let requests = client.requests.lock().unwrap();
            let body = serde_json::from_slice::<Value>(requests[1].body().unwrap().as_bytes().unwrap()).unwrap();
            let message = AuthMessage {
                chain,
                address: derive_account_from_private_key(&TEST_PRIVATE_KEY, chain).unwrap().address,
                auth_nonce: "q1".to_string(),
            };

            assert_eq!(run.state(), CheckState::Passed);
            assert!(verify_auth_signature(&message, body["signature"].as_str().unwrap()), "{chain}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn test_run_check_retries() {
        for (second, state) in [(200, CheckState::Passed), (503, CheckState::Failed)] {
            let client = Arc::new(MockCheckClient::new([vec![Err(ClientError::Network("refused".into()))], vec![Ok(mock_response(second, &json!("busy")))]]));
            let run = Checker::mock(client).run_check(&Check::mock(), &mut History::default()).await;

            assert_eq!(run.state(), state);
            assert_eq!(run.attempts.len(), 2);
            assert_eq!(run.attempts[0].failure().unwrap().1.reason, FailureReason::Connection);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn test_run_check_passes_on_an_accepted_answer() {
        let steps = [
            json!({ "url": "https://example.com/quotes", "save": { "id": "/id" }, "accept": { "closed": { "status": [400], "body": { "/message": { "includes": "closed" } } } } }),
            json!({ "url": "https://example.com/quotes/${id}" }),
        ];
        for (message, state, answer) in [("market is closed today", CheckState::Passed, Some("closed")), ("busy", CheckState::Failed, None)] {
            let client = Arc::new(MockCheckClient::new(vec![vec![Ok(mock_response(400, &json!({ "message": message })))]; 2]));
            let run = Checker::mock(client.clone()).run_check(&Check::mock_with_steps(&steps), &mut History::default()).await;

            assert_eq!((run.state(), run.answer()), (state, answer));
            assert!(client.requests.lock().unwrap().iter().all(|request| request.url().path() == "/quotes"));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn test_run_check_keeps_the_value_of_a_stale_run() {
        let check = Check::mock_with_steps(&[json!({ "url": "https://example.com/block", "record": { "block": { "path": "/block", "must": { "increase": "5m" } } } })]);
        let client = MockCheckClient::new(vec![vec![Ok(mock_response(200, &json!({ "block": 99 })))]; 2]);
        let mut history = History::mock("block", 100.0, SystemTime::now() - Duration::from_secs(301));

        let run = Checker::mock(Arc::new(client)).run_check(&check, &mut history).await;

        assert_eq!(run.attempts[1].failure().unwrap().1.reason, FailureReason::Stale);
        assert_eq!(run.values().collect::<Vec<_>>(), [(&"block".to_string(), &99.0)]);
    }

    #[tokio::test(start_paused = true)]
    async fn test_run_remembers_values_for_the_next_start() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("history.json");
        let step = json!({ "url": "https://example.com/block", "record": { "block": { "path": "/block", "must": { "increase": "5m" } } } });
        let at = SystemTime::now() - Duration::from_secs(60);
        let histories = Histories::from([("Example / Order".to_string(), History::mock("block", 100.0, at))]);
        history::save(&path, &histories).unwrap();

        let config = CheckerConfig {
            concurrency: 1,
            log: LogConfig { length: 100 },
            history: HistoryConfig { path: path.clone() },
            checks: vec![Check::mock_with_steps(&[step])],
        };
        let client = Arc::new(MockCheckClient::new([vec![Ok(mock_response(200, &json!({ "block": 100 })))]]));
        let (stop, shutdown) = watch::channel(false);
        tokio::join!(Checker::run(config, CheckerKeys::mock(), client.clone(), Arc::new(MockCheckReporter), shutdown), async {
            sleep(Duration::from_secs(1)).await;
            stop.send(true).unwrap();
        });

        assert_eq!(client.requests.lock().unwrap().len(), 1);
        assert_eq!(history::load(&path).unwrap(), histories);
    }

    #[tokio::test(start_paused = true)]
    async fn test_run_check_shortens_a_long_response() {
        let client = Arc::new(MockCheckClient::new(vec![vec![Ok(mock_response(503, &json!("busy".repeat(100))))]; 2]));
        let run = Checker::mock(client).run_check(&Check::mock(), &mut History::default()).await;

        assert_eq!(run.attempts[0].failure().unwrap().1.response.len(), 100);
    }

    #[tokio::test(start_paused = true)]
    async fn test_run_check_waits_for_the_expected_message() {
        let messages = [json!({ "event": "subscribed" }), json!({ "event": "prices" })];
        let step = json!({ "url": "wss://example.com/stream", "timeout": "5s", "expect": { "body": { "/event": "prices" } } });

        let client = MockCheckClient::new([messages.iter().map(|message| Ok(mock_response(None, message))).collect()]);
        let run = Checker::mock(Arc::new(client)).run_check(&Check::mock_with_steps(std::slice::from_ref(&step)), &mut History::default()).await;
        assert_eq!(run.state(), CheckState::Passed);

        let client = MockCheckClient::new([vec![], vec![Ok(mock_response(None, &messages[0]))]]);
        let run = Checker::mock(Arc::new(client)).run_check(&Check::mock_with_steps(&[step]), &mut History::default()).await;
        let failures = run.attempts.iter().filter_map(|attempt| attempt.failure()).map(|(_, failure)| (failure.reason, failure.message.as_str())).collect::<Vec<_>>();

        assert_eq!(run.state(), CheckState::Failed);
        assert_eq!(failures, [(FailureReason::Timeout, "no response in 5s"), (FailureReason::Body, r#"/event is "subscribed", expected "prices""#)]);
    }
}
