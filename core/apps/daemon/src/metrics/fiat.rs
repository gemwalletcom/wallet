use metrics::{Counter, Family, LabelEncoder, LabelSet, MetricsRegistry};
use services::fiat::{FiatMetrics, FiatTransactionOutcome};

use super::MetricsProvider;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct TransactionLabels {
    provider: String,
    transaction_type: String,
    chain: String,
    status: String,
    error: String,
}

impl LabelSet for TransactionLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("provider", &self.provider);
        encoder.add("type", &self.transaction_type);
        encoder.add("chain", &self.chain);
        encoder.add("status", &self.status);
        encoder.add("error", &self.error);
    }
}

#[derive(Default)]
pub struct FiatTransactionMetrics {
    transactions: Family<TransactionLabels, Counter>,
}

impl FiatMetrics for FiatTransactionMetrics {
    fn record_transaction(&self, outcome: FiatTransactionOutcome) {
        let labels = TransactionLabels {
            provider: outcome.provider.as_ref().to_string(),
            transaction_type: outcome.transaction_type.as_ref().to_string(),
            chain: outcome.chain.as_ref().to_string(),
            status: outcome.status.as_ref().to_string(),
            error: outcome.error.as_ref().map(AsRef::as_ref).unwrap_or_default().to_string(),
        };
        self.transactions.get_or_create(&labels).inc();
    }
}

impl MetricsProvider for FiatTransactionMetrics {
    fn register(&self, registry: &mut MetricsRegistry) {
        registry.register("fiat_transactions", "Fiat orders that reached a new status, by provider and error", self.transactions.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{Chain, FiatProviderName, FiatQuoteType, FiatTransactionError, FiatTransactionStatus};

    #[test]
    fn test_register_encodes_fiat_transactions() {
        let metrics = FiatTransactionMetrics::default();
        let outcome = |status, error: Option<FiatTransactionError>| FiatTransactionOutcome {
            provider: FiatProviderName::Paybis,
            transaction_type: FiatQuoteType::Buy,
            chain: Chain::Solana,
            status,
            error,
        };

        metrics.record_transaction(outcome(FiatTransactionStatus::Complete, None));
        metrics.record_transaction(outcome(FiatTransactionStatus::Failed, Some(FiatTransactionError::SecurityRejected)));
        metrics.record_transaction(outcome(FiatTransactionStatus::Failed, Some(FiatTransactionError::SecurityRejected)));

        let mut registry = MetricsRegistry::new();
        metrics.register(&mut registry);
        let output = registry.encode();

        assert!(output.contains(r#"fiat_transactions_total{provider="paybis",type="buy",chain="solana",status="complete",error=""} 1"#));
        assert!(output.contains(r#"fiat_transactions_total{provider="paybis",type="buy",chain="solana",status="failed",error="securityRejected"} 2"#));
    }
}
