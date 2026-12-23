use primitives::{Chain, ScanOutcome};

pub trait AssetMetrics: Send + Sync {
    fn record_added(&self, chain: Chain, count: usize);
    fn record_skipped(&self, chain: Chain, count: usize);
    fn record_scan(&self, chain: Chain, outcome: ScanOutcome);
}
