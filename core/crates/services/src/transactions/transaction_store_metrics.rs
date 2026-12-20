use primitives::Transaction;

pub trait TransactionStoreMetrics: Send + Sync {
    fn record_stored(&self, transaction: &Transaction);
}
