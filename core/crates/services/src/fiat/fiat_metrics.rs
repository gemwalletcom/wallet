use primitives::{Chain, FiatProviderName, FiatQuoteType, FiatTransactionStatus};

#[derive(Debug, Clone, PartialEq)]
pub struct FiatTransactionOutcome {
    pub provider: FiatProviderName,
    pub transaction_type: FiatQuoteType,
    pub chain: Chain,
    pub status: FiatTransactionStatus,
    pub error: Option<String>,
}

pub trait FiatMetrics: Send + Sync {
    fn record_transaction(&self, outcome: FiatTransactionOutcome);
}
