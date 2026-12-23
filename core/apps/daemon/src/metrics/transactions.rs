use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use metrics::{Family, Gauge, Histogram, LabelEncoder, LabelSet, MetricsRegistry, exponential_buckets};
use primitives::TransactionState;
use services::transactions::{TransactionQueue, TransactionQueueGroup, TransactionQueueMetrics};

use super::MetricsProvider;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct QueueLabels {
    queue: String,
    chain: String,
    transaction_type: String,
    to_chain: String,
    provider: String,
    state: String,
}

impl QueueLabels {
    fn new(queue: TransactionQueue, group: &TransactionQueueGroup, state: Option<TransactionState>) -> Self {
        Self {
            queue: queue.as_ref().to_string(),
            chain: group.chain.as_ref().to_string(),
            transaction_type: group.transaction_type.as_ref().map(|transaction_type| transaction_type.as_ref().to_string()).unwrap_or_default(),
            to_chain: group.to_chain.map(|chain| chain.as_ref().to_string()).unwrap_or_default(),
            provider: group.provider.map(|provider| provider.as_ref().to_string()).unwrap_or_default(),
            state: state.map(|state| state.as_ref().to_string()).unwrap_or_default(),
        }
    }
}

impl LabelSet for QueueLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("queue", &self.queue);
        encoder.add("chain", &self.chain);
        encoder.add("type", &self.transaction_type);
        encoder.add("provider", &self.provider);
        encoder.add("to_chain", &self.to_chain);
        encoder.add("state", &self.state);
    }
}

pub struct TransactionMetrics {
    queues: Mutex<BTreeMap<TransactionQueue, BTreeMap<TransactionQueueGroup, usize>>>,
    completion: Family<QueueLabels, Histogram>,
}

impl Default for TransactionMetrics {
    fn default() -> Self {
        Self {
            queues: Mutex::default(),
            completion: Family::new_with_constructor(|| Histogram::new(exponential_buckets(1.0, 2.0, 18))),
        }
    }
}

impl TransactionQueueMetrics for TransactionMetrics {
    fn record_queue(&self, queue: TransactionQueue, counts: BTreeMap<TransactionQueueGroup, usize>) {
        super::locked(&self.queues).insert(queue, counts);
    }

    fn record_completion(&self, queue: TransactionQueue, group: TransactionQueueGroup, state: TransactionState, elapsed: Duration) {
        self.completion.get_or_create(&QueueLabels::new(queue, &group, Some(state))).observe(elapsed.as_secs_f64());
    }
}

impl MetricsProvider for TransactionMetrics {
    fn register(&self, registry: &mut MetricsRegistry) {
        let queue_size = Family::<QueueLabels, Gauge>::default();
        for (queue, counts) in super::locked(&self.queues).iter() {
            for (group, count) in counts {
                queue_size.get_or_create(&QueueLabels::new(*queue, group, None)).set(*count as i64);
            }
        }
        registry.register("transactions_queue_size", "Transactions waiting in each queue", queue_size);
        registry.register("transactions_queue_completion_seconds", "Time from entering a queue to its final state", self.completion.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use metrics::MetricsRegistry;
    use primitives::{Chain, SwapProvider};

    #[test]
    fn test_register_encodes_queue_metrics() {
        let metrics = TransactionMetrics::default();
        let near_intents = TransactionQueueGroup::swap(Chain::Near, Some(Chain::Ethereum), Some(SwapProvider::NearIntents));
        metrics.record_queue(TransactionQueue::Pending, BTreeMap::from([(TransactionQueueGroup::new(Chain::HyperCore), 2)]));
        metrics.record_queue(TransactionQueue::InTransit, BTreeMap::from([(near_intents.clone(), 3)]));
        metrics.record_queue(TransactionQueue::Pending, BTreeMap::from([(TransactionQueueGroup::new(Chain::Solana), 1)]));
        metrics.record_completion(TransactionQueue::InTransit, near_intents, TransactionState::Refunded, Duration::from_secs(90));

        let mut registry = MetricsRegistry::new();
        metrics.register(&mut registry);
        let output = registry.encode();

        assert!(output.contains(r#"transactions_queue_size{queue="pending",chain="solana",type="",provider="",to_chain="",state=""} 1"#));
        assert!(output.contains(r#"transactions_queue_size{queue="in_transit",chain="near",type="swap",provider="near_intents",to_chain="ethereum",state=""} 3"#));
        assert!(!output.contains(r#"chain="hypercore""#));
        assert!(output.contains(r#"transactions_queue_completion_seconds_count{queue="in_transit",chain="near",type="swap",provider="near_intents",to_chain="ethereum",state="refunded"} 1"#));
        assert!(output.contains(r#"transactions_queue_completion_seconds_sum{queue="in_transit",chain="near",type="swap",provider="near_intents",to_chain="ethereum",state="refunded"} 90.0"#));
    }
}
