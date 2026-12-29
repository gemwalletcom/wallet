use std::sync::Mutex;

use primitives::FiatTransactionStatus;

use crate::fiat::{FiatMetrics, FiatTransactionOutcome};

#[derive(Default)]
pub(crate) struct RecordingFiatMetrics {
    statuses: Mutex<Vec<FiatTransactionStatus>>,
}

impl RecordingFiatMetrics {
    pub(crate) fn statuses(&self) -> Vec<FiatTransactionStatus> {
        self.statuses.lock().unwrap().clone()
    }
}

impl FiatMetrics for RecordingFiatMetrics {
    fn record_transaction(&self, outcome: FiatTransactionOutcome) {
        self.statuses.lock().unwrap().push(outcome.status);
    }
}
