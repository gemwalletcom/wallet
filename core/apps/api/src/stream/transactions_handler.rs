use std::collections::{HashMap, HashSet};
use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use gem_tracing::error_fields;
use primitives::{AssetId, StreamTransactionsUpdate, TransactionId, WalletId};
use services::transactions::TransactionsClient;
use tokio::time::{Instant, sleep_until};

#[derive(Debug, Clone, Copy)]
pub struct StreamTransactionsConfig {
    pub limit: usize,
    pub interval: Duration,
}

pub struct TransactionsHandler {
    client: Arc<TransactionsClient>,
    device_row_id: i32,
    limit: usize,
    windows: TransactionsWindows,
}

impl TransactionsHandler {
    pub fn new(client: Arc<TransactionsClient>, device_row_id: i32, config: StreamTransactionsConfig) -> Self {
        Self {
            client,
            device_row_id,
            limit: config.limit,
            windows: TransactionsWindows::new(config.interval),
        }
    }

    pub fn record_update(&mut self, update: StreamTransactionsUpdate) -> Option<StreamTransactionsUpdate> {
        self.windows.record_update(update)
    }

    pub async fn next_update(&mut self) -> StreamTransactionsUpdate {
        self.windows.next_update().await
    }

    pub fn take_updates(&mut self) -> Vec<StreamTransactionsUpdate> {
        self.windows.take_updates()
    }

    pub async fn with_details(&self, update: StreamTransactionsUpdate) -> StreamTransactionsUpdate {
        if update.transactions.len() > self.limit {
            return update;
        }
        match self.client.get_transactions_by_ids(self.device_row_id, &update.wallet_id, update.transactions.clone()).await {
            Ok(details) => StreamTransactionsUpdate { details: Some(details), ..update },
            Err(error) => {
                error_fields!("websocket failed to load transactions", message = format!("{error:?}"));
                update
            }
        }
    }
}

struct TransactionsWindow {
    ends_at: Instant,
    transactions: HashSet<TransactionId>,
    asset_ids: HashSet<AssetId>,
}

impl TransactionsWindow {
    fn into_update(self, wallet_id: WalletId) -> Option<StreamTransactionsUpdate> {
        (!self.transactions.is_empty()).then(|| StreamTransactionsUpdate {
            wallet_id,
            transactions: self.transactions.into_iter().collect(),
            asset_ids: self.asset_ids.into_iter().collect(),
            details: None,
        })
    }
}

struct TransactionsWindows {
    interval: Duration,
    windows: HashMap<WalletId, TransactionsWindow>,
}

impl TransactionsWindows {
    fn new(interval: Duration) -> Self {
        Self { interval, windows: HashMap::new() }
    }

    fn record_update(&mut self, update: StreamTransactionsUpdate) -> Option<StreamTransactionsUpdate> {
        let Some(window) = self.windows.get_mut(&update.wallet_id) else {
            self.open_window(update.wallet_id.clone());
            return Some(update);
        };
        window.transactions.extend(update.transactions);
        window.asset_ids.extend(update.asset_ids);
        None
    }

    async fn next_update(&mut self) -> StreamTransactionsUpdate {
        loop {
            let Some((wallet_id, ends_at)) = self.windows.iter().map(|(wallet_id, window)| (wallet_id.clone(), window.ends_at)).min_by_key(|(_, ends_at)| *ends_at) else {
                return pending().await;
            };
            sleep_until(ends_at).await;
            if let Some(update) = self.windows.remove(&wallet_id).and_then(|window| window.into_update(wallet_id.clone())) {
                self.open_window(wallet_id);
                return update;
            }
        }
    }

    fn take_updates(&mut self) -> Vec<StreamTransactionsUpdate> {
        self.windows.drain().filter_map(|(wallet_id, window)| window.into_update(wallet_id)).collect()
    }

    fn open_window(&mut self, wallet_id: WalletId) {
        let window = TransactionsWindow {
            ends_at: Instant::now() + self.interval,
            transactions: HashSet::new(),
            asset_ids: HashSet::new(),
        };
        self.windows.insert(wallet_id, window);
    }
}

#[cfg(test)]
mod tests {
    use primitives::Chain;
    use tokio::time::timeout;

    use super::*;

    const INTERVAL: Duration = Duration::from_secs(5);

    #[tokio::test(start_paused = true)]
    async fn test_first_update_is_immediate_and_later_ones_merge() {
        let update = |hash| StreamTransactionsUpdate::mock("0x1", Chain::Tron, hash);
        let started_at = Instant::now();
        let mut windows = TransactionsWindows::new(INTERVAL);

        assert_eq!(windows.record_update(update("a")), Some(update("a")));
        assert_eq!(windows.record_update(update("b")), None);
        assert_eq!(windows.record_update(update("c")), None);

        let merged = windows.next_update().await;
        assert_eq!(started_at.elapsed(), INTERVAL);
        assert_eq!(merged.transactions.into_iter().collect::<HashSet<_>>(), HashSet::from(["b", "c"].map(|hash| TransactionId::new(Chain::Tron, hash.to_string()))));
        assert_eq!(merged.asset_ids, update("b").asset_ids);

        assert_eq!(windows.record_update(update("d")), None);
        assert_eq!(windows.next_update().await, update("d"));
        assert_eq!(started_at.elapsed(), INTERVAL * 2);

        assert!(timeout(INTERVAL * 2, windows.next_update()).await.is_err());
        assert_eq!(windows.record_update(update("e")), Some(update("e")));
    }

    #[tokio::test(start_paused = true)]
    async fn test_wallets_do_not_wait_for_each_other() {
        let (first, second) = (StreamTransactionsUpdate::mock("0x1", Chain::Tron, "a"), StreamTransactionsUpdate::mock("0x2", Chain::Tron, "a"));
        let mut windows = TransactionsWindows::new(INTERVAL);

        assert_eq!(windows.record_update(first.clone()), Some(first));
        assert_eq!(windows.record_update(second.clone()), Some(second));
        assert_eq!(windows.take_updates(), vec![]);
    }

    #[tokio::test(start_paused = true)]
    async fn test_take_updates_returns_what_was_held() {
        let update = StreamTransactionsUpdate::mock("0x1", Chain::Tron, "a");
        let mut windows = TransactionsWindows::new(INTERVAL);

        windows.record_update(update.clone());
        windows.record_update(update.clone());

        assert_eq!(windows.take_updates(), vec![update]);
        assert_eq!(windows.take_updates(), vec![]);
    }
}
