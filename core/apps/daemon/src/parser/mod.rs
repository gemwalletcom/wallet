mod parser_options;

pub use parser_options::ParserOptions;

use std::{
    collections::BTreeMap,
    error::Error,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use crate::health::HealthState;
use crate::metrics::parser::ParserMetrics;
use crate::reporters::parser::ParserReporter;
use chain_traits::{BlockNotAvailable, ChainTraits};
use gem_tracing::{DurationMs, error_with_fields, info_with_fields};
use primitives::{Chain, Transaction};
use services::Services;
use settings::Settings;
use streamer::{StreamProducer, StreamProducerQueue, TransactionsPayload};

use crate::shutdown::{self, ShutdownReceiver, ShutdownSender};
use services::transactions::{BlockPlan, BlockPlanKind, ParserState, ParserStateService, latest_block_for_state, min_interval_for_state, plan_next_block, should_reload_catchup, timeout_for_state};

pub struct Parser {
    chain: Chain,
    provider: Box<dyn ChainTraits>,
    stream_producer: StreamProducer,
    state_service: ParserStateService,
    reporter: ParserReporter,
    options: ParserOptions,
    shutdown: ShutdownReceiver,
    block_transactions: Mutex<BTreeMap<u64, Vec<Transaction>>>,
}

impl Parser {
    pub fn new(provider: Box<dyn ChainTraits>, stream_producer: StreamProducer, state_service: ParserStateService, parser_metrics: Arc<ParserMetrics>, options: ParserOptions, shutdown: ShutdownReceiver) -> Self {
        let chain = provider.get_chain();
        let reporter = ParserReporter::new(chain, parser_metrics);
        Self {
            chain,
            provider,
            stream_producer,
            state_service,
            reporter,
            options,
            shutdown,
            block_transactions: Mutex::default(),
        }
    }

    fn is_shutdown(&self) -> bool {
        *self.shutdown.borrow()
    }

    async fn sleep_or_shutdown(&self, duration: Duration) -> bool {
        shutdown::sleep_or_shutdown(duration, &self.shutdown).await
    }

    async fn set_blocks(&self, current_block: i64, latest_block: i64, state: &ParserState) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let updated = self.state_service.set_blocks(state.current_block, current_block, latest_block).await?;
        if updated {
            self.reporter.update_state(current_block, latest_block, state.is_enabled);
        }
        Ok(updated)
    }

    fn retry_after(&self, error: &(dyn Error + Send + Sync + 'static), state: &ParserState, blocks: &str, duration: Duration) -> Duration {
        if BlockNotAvailable::matches(error) {
            let retry = min_interval_for_state(state, self.options.min_check);
            info_with_fields!("parser block not available", chain = self.chain.as_ref(), blocks = blocks, duration = DurationMs(duration), next_check = DurationMs(retry));
            retry
        } else {
            let retry = timeout_for_state(state, Duration::ZERO, self.options.min_check, self.options.max_check);
            error_with_fields!("parser parse_block", error, chain = self.chain.as_ref(), blocks = blocks, duration = DurationMs(duration), next_check = DurationMs(retry));
            retry
        }
    }

    async fn run_block_plan(&self, plan: BlockPlan, state: &ParserState, latest_block: i64) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let start = Instant::now();
        let blocks_desc = format!("{:?}", plan.range.blocks);

        match plan.kind {
            BlockPlanKind::Enqueue => {
                self.stream_producer.publish_blocks(self.chain, &plan.range.blocks).await?;
                if !self.set_blocks(plan.range.end_block, latest_block, state).await? {
                    return Ok(false);
                }

                info_with_fields!(
                    "block add to queue",
                    chain = self.chain.as_ref(),
                    blocks = blocks_desc,
                    remaining = plan.range.remaining,
                    duration = DurationMs(start.elapsed())
                );
                return Ok(true);
            }
            BlockPlanKind::Parse => {}
        }

        match self.parse_blocks(plan.range.blocks).await {
            Ok(result) => {
                if !self.set_blocks(plan.range.end_block, latest_block, state).await? {
                    return Ok(false);
                }

                info_with_fields!(
                    "block complete",
                    chain = self.chain.as_ref(),
                    blocks = blocks_desc,
                    transactions = result,
                    remaining = plan.range.remaining,
                    duration = DurationMs(start.elapsed())
                );
            }
            Err(error) => {
                self.sleep_or_shutdown(self.retry_after(&*error, state, &blocks_desc, start.elapsed())).await;
                return Ok(false);
            }
        }

        Ok(!(state.timeout_between_blocks > 0 && self.sleep_or_shutdown(Duration::from_millis(state.timeout_between_blocks as u64)).await))
    }

    async fn run_block_plans(&self, mut state: ParserState, latest_block: i64) -> Result<(), Box<dyn Error + Send + Sync>> {
        let started = Instant::now();
        let mut processed_blocks = 0;

        while let Some(plan) = plan_next_block(&state, state.current_block, latest_block) {
            if self.is_shutdown() {
                break;
            }

            let block_count = plan.range.blocks.len() as i64;
            if !self.run_block_plan(plan, &state, latest_block).await? {
                break;
            }
            processed_blocks += block_count;

            if should_reload_catchup(processed_blocks, self.options.catchup_reload_interval, started.elapsed(), self.options.max_check) {
                break;
            }

            state = self.state_service.get_state().await?;
            self.reporter.update_state(state.current_block, latest_block, state.is_enabled);
        }

        Ok(())
    }

    pub async fn start(&self) -> Result<(), Box<dyn Error + Send + Sync>> {
        let mut latest_seen = LatestBlockSeen::default();

        loop {
            if self.is_shutdown() {
                info_with_fields!("shutdown requested", chain = self.chain.as_ref());
                break;
            }

            let state = self.state_service.get_state().await?;

            if !state.is_enabled {
                self.reporter.update_state(state.current_block, state.latest_block, state.is_enabled);
                self.sleep_or_shutdown(self.options.max_check).await;
                continue;
            }

            let latest_block = match self.provider.get_block_latest_number().await {
                Ok(block) => latest_block_for_state(&state, block),
                Err(error) => {
                    error_with_fields!("parser latest_block", &*error, chain = self.chain.as_ref());
                    self.sleep_or_shutdown(self.options.error_interval).await;
                    continue;
                }
            };
            let since_latest_block = latest_seen.observe(latest_block, Instant::now());
            let current_block = if state.current_block == 0 { latest_block } else { state.current_block };
            self.reporter.update_state(current_block, latest_block, state.is_enabled);

            if current_block + state.await_blocks as i64 >= latest_block {
                if (current_block, latest_block) != (state.current_block, state.latest_block) {
                    self.set_blocks(current_block, latest_block, &state).await?;
                }
                let timeout = timeout_for_state(&state, since_latest_block, self.options.min_check, self.options.max_check);
                info_with_fields!(
                    "parser ahead",
                    chain = self.chain.as_ref(),
                    current_block = current_block,
                    latest_block = latest_block,
                    await_blocks = state.await_blocks,
                    next_check = DurationMs(timeout)
                );
                self.sleep_or_shutdown(timeout).await;
                continue;
            }

            self.run_block_plans(state, latest_block).await?;
        }

        info_with_fields!("parser stopped", chain = self.chain.as_ref());

        Ok(())
    }

    async fn parse_blocks(&self, blocks: Vec<u64>) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let missing = missing_blocks(&self.block_transactions.lock().unwrap(), &blocks);
        let results = self.provider.get_transactions_in_blocks(missing).await;

        let transactions = {
            let mut block_transactions = self.block_transactions.lock().unwrap();
            let mut failure: Option<Box<dyn Error + Send + Sync>> = None;
            for (block, result) in results {
                match result {
                    Ok(transactions) => {
                        block_transactions.insert(block, transactions);
                    }
                    Err(error) => {
                        failure = match failure {
                            Some(existing) if !BlockNotAvailable::matches(&*existing) => Some(existing),
                            _ => Some(error),
                        }
                    }
                }
            }
            if let Some(error) = failure {
                return Err(error);
            }
            take_blocks(&mut block_transactions, &blocks)
        };
        self.reporter.record_transactions(&transactions);
        let payload = TransactionsPayload::new_with_notify(self.chain, blocks, transactions);
        self.stream_producer.publish_transactions(payload).await
    }
}

#[derive(Default)]
struct LatestBlockSeen(Option<(i64, Instant)>);

impl LatestBlockSeen {
    fn observe(&mut self, block: i64, now: Instant) -> Duration {
        match self.0 {
            Some((seen, seen_at)) if block <= seen => now.saturating_duration_since(seen_at),
            _ => {
                self.0 = Some((block, now));
                Duration::ZERO
            }
        }
    }
}

fn missing_blocks<T>(block_transactions: &BTreeMap<u64, T>, blocks: &[u64]) -> Vec<u64> {
    blocks.iter().copied().filter(|block| !block_transactions.contains_key(block)).collect()
}

fn take_blocks<T>(block_transactions: &mut BTreeMap<u64, Vec<T>>, blocks: &[u64]) -> Vec<T> {
    let items = blocks.iter().filter_map(|block| block_transactions.remove(block)).flatten().collect();
    if let Some(last) = blocks.iter().max() {
        block_transactions.retain(|block, _| block > last);
    }
    items
}

pub async fn run(settings: Settings, chain: Option<Chain>, health_state: Arc<HealthState>, parser_metrics: Arc<ParserMetrics>, shutdown_sender: ShutdownSender, shutdown: ShutdownReceiver) -> Result<(), Box<dyn Error + Send + Sync>> {
    let services = Services::new(Arc::new(settings.clone()))?;

    let config = services.config();
    let catchup_reload_interval = config.get_i64(config_keys::ConfigKey::ParserCatchupReloadInterval).await?;
    let min_check = config.get_duration(config_keys::ConfigKey::ParserMinCheckInterval).await?;
    let max_check = config.get_duration(config_keys::ConfigKey::ParserMaxCheckInterval).await?;
    let error_interval = config.get_duration(config_keys::ConfigKey::ParserErrorInterval).await?;

    let chains: Vec<Chain> = if let Some(chain) = chain { vec![chain] } else { services.parser_chains().await? };

    let chain_names = chains.iter().map(Chain::as_ref).collect::<Vec<_>>().join(",");
    let checks = format!("{}..{}", gem_tracing::human_duration(min_check), gem_tracing::human_duration(max_check));
    info_with_fields!(
        "parser start",
        chains = chain_names,
        checks = checks,
        retry = DurationMs(settings.parser.timeout),
        error_retry = DurationMs(error_interval),
        catchup_reload = catchup_reload_interval
    );

    let shutdown_timeout = settings.parser.shutdown.timeout;

    let signal_handle = shutdown::spawn_signal_handler(shutdown_sender);

    let mut handles = Vec::new();

    for chain in chains {
        let state_service = services.parser_state(chain);
        let parser_metrics = parser_metrics.clone();
        let shutdown = shutdown.clone();
        let settings = settings.clone();

        let provider = chain_providers::ProviderFactory::new_from_settings_with_user_agent(chain, &settings, &gem_reqwest::service_user_agent(gem_reqwest::Service::Parser, None));

        let stream_producer = services.stream_producer(format!("parser_{chain}").as_str(), shutdown.clone()).await?;

        let options = ParserOptions {
            timeout: settings.parser.timeout,
            catchup_reload_interval,
            min_check,
            max_check,
            error_interval,
        };

        handles.push(tokio::spawn(async move {
            run_parser(state_service, parser_metrics, stream_producer, provider, options, shutdown).await;
        }));
    }

    health_state.set_ready();
    info_with_fields!("parsers ready", chains = handles.len());

    signal_handle.await.ok();
    info_with_fields!("waiting for parser shutdown", tasks = handles.len());
    let _ = shutdown::wait_with_timeout(handles, shutdown_timeout).await;

    info_with_fields!("all parsers stopped", status = "ok");
    Ok(())
}

async fn run_parser(state_service: ParserStateService, parser_metrics: Arc<ParserMetrics>, stream_producer: StreamProducer, provider: Box<dyn ChainTraits>, options: ParserOptions, shutdown: ShutdownReceiver) {
    let chain = provider.get_chain();
    let timeout = options.timeout;

    let parser = Parser::new(provider, stream_producer, state_service, parser_metrics, options, shutdown.clone());

    loop {
        if *shutdown.borrow() {
            break;
        }

        if let Err(error) = parser.start().await {
            error_with_fields!("parser error", &*error, chain = chain.as_ref());

            if shutdown::sleep_or_shutdown(timeout, &shutdown).await {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_latest_block_seen_times_from_first_sight() {
        let start = Instant::now();
        let mut seen = LatestBlockSeen::default();

        assert_eq!(seen.observe(100, start), Duration::ZERO);
        assert_eq!(seen.observe(100, start + Duration::from_secs(8)), Duration::from_secs(8));
        assert_eq!(seen.observe(99, start + Duration::from_secs(9)), Duration::from_secs(9));
        assert_eq!(seen.observe(101, start + Duration::from_secs(12)), Duration::ZERO);
        assert_eq!(seen.observe(101, start + Duration::from_secs(13)), Duration::from_secs(1));
    }

    #[test]
    fn test_missing_blocks_skips_blocks_in_memory() {
        let block_transactions = BTreeMap::from([(11, vec!["b"])]);

        assert_eq!(missing_blocks(&block_transactions, &[10, 11, 12]), vec![10, 12]);
    }

    #[test]
    fn test_take_blocks_in_block_order_and_drops_older() {
        let mut block_transactions = BTreeMap::from([(8, vec!["stale"]), (12, vec!["c"]), (10, vec!["a"]), (11, vec!["b1", "b2"]), (13, vec!["next"])]);

        assert_eq!(take_blocks(&mut block_transactions, &[10, 11, 12]), vec!["a", "b1", "b2", "c"]);
        assert_eq!(block_transactions, BTreeMap::from([(13, vec!["next"])]));
    }
}
