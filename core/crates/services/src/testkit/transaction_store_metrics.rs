use std::sync::Mutex;

use primitives::Transaction;

use crate::transactions::TransactionStoreMetrics;

#[derive(Default)]
pub(crate) struct RecordingTransactionStoreMetrics {
    stored: Mutex<Vec<Transaction>>,
}

impl RecordingTransactionStoreMetrics {
    pub(crate) fn stored(&self) -> Vec<Transaction> {
        self.stored.lock().unwrap().clone()
    }
}

impl TransactionStoreMetrics for RecordingTransactionStoreMetrics {
    fn record_stored(&self, transaction: &Transaction) {
        self.stored.lock().unwrap().push(transaction.clone());
    }
}
