use metrics::{Counter, Family, LabelEncoder, LabelSet, MetricsRegistry};
use primitives::{Chain, ScanOutcome, Transaction, TransactionState, TransactionType};
use services::assets::AssetMetrics;
use services::transactions::TransactionStoreMetrics;

use super::MetricsProvider;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct ChainLabels {
    chain: Chain,
}

impl LabelSet for ChainLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("chain", self.chain.as_ref());
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct AssetScanLabels {
    chain: Chain,
    outcome: ScanOutcome,
}

impl LabelSet for AssetScanLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("chain", self.chain.as_ref());
        encoder.add("outcome", self.outcome.as_ref());
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct TransactionLabels {
    chain: Chain,
    transaction_type: TransactionType,
    state: TransactionState,
}

impl LabelSet for TransactionLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("chain", self.chain.as_ref());
        encoder.add("type", self.transaction_type.as_ref());
        encoder.add("state", self.state.as_ref());
    }
}

#[derive(Default)]
pub struct IndexerMetrics {
    assets_added: Family<ChainLabels, Counter>,
    assets_skipped: Family<ChainLabels, Counter>,
    asset_scans: Family<AssetScanLabels, Counter>,
    transactions_stored: Family<TransactionLabels, Counter>,
}

impl AssetMetrics for IndexerMetrics {
    fn record_added(&self, chain: Chain, count: usize) {
        self.assets_added.get_or_create(&ChainLabels { chain }).inc_by(count as u64);
    }

    fn record_skipped(&self, chain: Chain, count: usize) {
        self.assets_skipped.get_or_create(&ChainLabels { chain }).inc_by(count as u64);
    }

    fn record_scan(&self, chain: Chain, outcome: ScanOutcome) {
        self.asset_scans.get_or_create(&AssetScanLabels { chain, outcome }).inc();
    }
}

impl TransactionStoreMetrics for IndexerMetrics {
    fn record_stored(&self, transaction: &Transaction) {
        let labels = TransactionLabels {
            chain: transaction.id.chain,
            transaction_type: transaction.transaction_type.clone(),
            state: transaction.state,
        };
        self.transactions_stored.get_or_create(&labels).inc();
    }
}

impl MetricsProvider for IndexerMetrics {
    fn register(&self, registry: &mut MetricsRegistry) {
        registry.register("assets_added", "Assets added after a token lookup", self.assets_added.clone());
        registry.register("assets_skipped", "Unknown tokens not fetched for addresses over the token limit", self.assets_skipped.clone());
        registry.register("asset_scans", "Token security scans by outcome", self.asset_scans.clone());
        registry.register("transactions_stored", "Transactions stored for the first time", self.transactions_stored.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_encodes_indexer_metrics() {
        let metrics = IndexerMetrics::default();
        metrics.record_added(Chain::Ethereum, 2);
        metrics.record_added(Chain::Ethereum, 1);
        metrics.record_skipped(Chain::Solana, 40);
        metrics.record_scan(Chain::Ethereum, ScanOutcome::Malicious);
        metrics.record_scan(Chain::Solana, ScanOutcome::Error);
        metrics.record_scan(Chain::Solana, ScanOutcome::Error);
        metrics.record_stored(&Transaction::mock());
        metrics.record_stored(&Transaction::mock_swap());
        metrics.record_stored(&Transaction::mock_swap());

        let mut registry = MetricsRegistry::new();
        metrics.register(&mut registry);
        let output = registry.encode();

        assert!(output.contains(r#"assets_added_total{chain="ethereum"} 3"#));
        assert!(output.contains(r#"assets_skipped_total{chain="solana"} 40"#));
        assert!(output.contains(r#"asset_scans_total{chain="ethereum",outcome="malicious"} 1"#));
        assert!(output.contains(r#"asset_scans_total{chain="solana",outcome="error"} 2"#));
        assert!(output.contains(r#"transactions_stored_total{chain="ethereum",type="transfer",state="confirmed"} 1"#));
        assert!(output.contains(r#"transactions_stored_total{chain="ethereum",type="swap",state="pending"} 2"#));
    }
}
