use primitives::{Chain, PerpetualPosition};

pub trait PerpetualMetrics: Send + Sync {
    fn record_positions(&self, chain: Chain, positions: Vec<PerpetualPosition>);
}
