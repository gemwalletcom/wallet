pub mod rules;

use std::time::Duration;

use primitives::{Chain, ConnectionComponent, ConnectionStatus};

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum GemRefreshKind {
    Market,
    Wallet,
    Chart,
    Confirm { chain: Chain },
    Receive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct GemReconnection {
    pub next_attempt: usize,
    pub delay: Duration,
}

#[derive(Default, uniffi::Object)]
pub struct GemConnectionService {}

#[uniffi::export]
impl GemConnectionService {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {}
    }

    pub fn reconnection(&self, attempt: usize, connected: Duration) -> GemReconnection {
        rules::reconnection(attempt, connected)
    }

    pub fn refresh_interval(&self, kind: GemRefreshKind, status: ConnectionStatus) -> Duration {
        rules::refresh_interval(kind, status)
    }

    pub fn resets_component_health(&self, component: ConnectionComponent, is_healthy: bool, was_healthy: Option<bool>) -> bool {
        rules::resets_component_health(component, is_healthy, was_healthy)
    }
}
