use std::sync::Mutex;

use primitives::{Chain, ScanOutcome};

use crate::assets::AssetMetrics;

#[derive(Default)]
pub(crate) struct RecordingAssetMetrics {
    added: Mutex<Vec<(Chain, usize)>>,
    skipped: Mutex<Vec<(Chain, usize)>>,
    scans: Mutex<Vec<(Chain, ScanOutcome)>>,
}

impl RecordingAssetMetrics {
    pub(crate) fn added(&self) -> Vec<(Chain, usize)> {
        self.added.lock().unwrap().clone()
    }

    pub(crate) fn skipped(&self) -> Vec<(Chain, usize)> {
        self.skipped.lock().unwrap().clone()
    }

    pub(crate) fn scans(&self) -> Vec<(Chain, ScanOutcome)> {
        self.scans.lock().unwrap().clone()
    }
}

impl AssetMetrics for RecordingAssetMetrics {
    fn record_added(&self, chain: Chain, count: usize) {
        self.added.lock().unwrap().push((chain, count));
    }

    fn record_skipped(&self, chain: Chain, count: usize) {
        self.skipped.lock().unwrap().push((chain, count));
    }

    fn record_scan(&self, chain: Chain, outcome: ScanOutcome) {
        self.scans.lock().unwrap().push((chain, outcome));
    }
}
