pub mod model;
pub mod rules;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;
pub mod tracker;

use crate::services::error::GemServiceError;
use crate::services::failures::record;
use std::sync::Arc;

use async_trait::async_trait;
use primitives::{Chain, DateTime, Transaction, TransactionId, TransactionState, TransactionUpdate, WalletId};

pub use model::{GemPendingTransaction, GemPostProcessingFailure, GemPostProcessingStep, GemTransactionStateResult, GemTransactionStateUpdate};
pub use store::GemTransactionStateStore;
use tracker::{GemTransactionUpdater, Tracking, poll};

use crate::gateway::GemGateway;
use crate::payment::GemPaymentService;
use crate::services::balance::GemBalanceService;
use crate::services::nft::GemNftService;
use crate::services::stake::GemStakeService;

#[uniffi::export(with_foreign)]
pub trait GemTransactionStatusService: Send + Sync {
    fn track(&self, wallet_id: WalletId, transactions: Vec<Transaction>);
}

#[derive(uniffi::Object)]
pub struct GemTransactionStateService {
    gateway: Arc<GemGateway>,
    store: Arc<dyn GemTransactionStateStore>,
    balance: Arc<GemBalanceService>,
    stake: Arc<GemStakeService>,
    nft: Arc<GemNftService>,
    payments: Arc<GemPaymentService>,
    tracking: Tracking,
}

#[uniffi::export]
impl GemTransactionStateService {
    #[uniffi::constructor]
    pub fn new(gateway: Arc<GemGateway>, store: Arc<dyn GemTransactionStateStore>, balance: Arc<GemBalanceService>, stake: Arc<GemStakeService>, nft: Arc<GemNftService>, payments: Arc<GemPaymentService>) -> Self {
        Self {
            gateway,
            store,
            balance,
            stake,
            nft,
            payments,
            tracking: Tracking::default(),
        }
    }

    pub async fn track_pending(&self) -> Result<(), GemServiceError> {
        let pending = self.store.get_pending_transactions(TransactionState::pending()).await?;
        let tracked = pending.into_iter().map(|pending| self.track_transaction(pending.wallet_id, pending.transaction));
        futures::future::join_all(tracked).await;
        Ok(())
    }

    pub async fn track(&self, wallet_id: WalletId, transactions: Vec<Transaction>) -> Result<(), GemServiceError> {
        self.enable_transaction_assets(wallet_id.clone(), transactions.clone()).await?;
        let tracked = transactions.into_iter().map(|transaction| self.track_transaction(wallet_id.clone(), transaction));
        futures::future::join_all(tracked).await;
        Ok(())
    }

    pub fn stop_tracking(&self) {
        self.tracking.cancel();
    }
}

impl GemTransactionStateService {
    pub async fn clear_pending_transactions(&self) -> Result<(), GemServiceError> {
        for pending in self.store.get_pending_transactions(TransactionState::pending()).await? {
            self.store.delete_transaction(pending.wallet_id, pending.transaction.id).await?;
        }
        Ok(())
    }

    pub async fn add_transactions(&self, wallet_id: WalletId, transactions: Vec<Transaction>) -> Result<(), GemServiceError> {
        self.store.add_transactions(wallet_id, transactions).await
    }

    pub async fn pending_nonces(&self, chain: Chain, sender: &str) -> Result<Vec<u64>, GemServiceError> {
        let pending = self.store.get_pending_transactions(TransactionState::pending()).await?;
        Ok(rules::pending_nonces(&pending, chain, sender, DateTime::now()))
    }

    async fn enable_transaction_assets(&self, wallet_id: WalletId, transactions: Vec<Transaction>) -> Result<(), GemServiceError> {
        let asset_ids = rules::assets_to_enable(&transactions);
        if asset_ids.is_empty() {
            return Ok(());
        }
        self.balance.enable_assets(wallet_id, asset_ids).await
    }

    pub async fn update(&self, wallet_id: WalletId, transaction: Transaction) -> Result<Option<GemTransactionStateResult>, GemServiceError> {
        let update = match rules::payment_link(&transaction) {
            Some(link) => self.payments.transaction_update(transaction.hash(), &link).await.map_err(|error| error.to_string()),
            None => self.gateway.get_transaction_update(transaction.clone()).await.map_err(|error| error.to_string()),
        };
        let transaction = match &update {
            Ok(update) => rules::updated_transaction(transaction, &update.changes).map_err(GemServiceError::core)?,
            Err(_) => transaction,
        };
        let _ = self.balance.enable_assets(wallet_id.clone(), rules::refund_assets_to_enable(&transaction)).await;
        let previous_state = transaction.state;
        let result = merge_update(self.store.as_ref(), wallet_id.clone(), transaction.clone(), update, DateTime::now()).await?;
        let Some(mut result) = result else {
            return Ok(None);
        };
        result.failures = self.post_process(wallet_id, &transaction, previous_state, result.state).await;
        Ok(Some(result))
    }

    async fn track_transaction(&self, wallet_id: WalletId, transaction: Transaction) {
        poll(self, self.store.as_ref(), &self.tracking, rules::poll_configuration, wallet_id, transaction).await;
    }

    async fn post_process(&self, wallet_id: WalletId, transaction: &Transaction, previous_state: TransactionState, state: TransactionState) -> Vec<GemPostProcessingFailure> {
        let Some(processing) = rules::post_processing(transaction, previous_state, state) else {
            return Vec::new();
        };
        let mut failures = Vec::new();
        record(&mut failures, GemPostProcessingStep::Balances, self.balance.update(wallet_id.clone(), processing.balance_asset_ids)).await;
        for chain in processing.stake_chains {
            record(&mut failures, GemPostProcessingStep::Stake, self.stake.sync_wallet(wallet_id.clone(), chain, transaction.from.clone())).await;
        }
        for asset_id in processing.earn_asset_ids {
            record(&mut failures, GemPostProcessingStep::Earn, self.stake.sync_earn_wallet(wallet_id.clone(), asset_id, transaction.from.clone())).await;
        }
        if processing.sync_nfts {
            record(&mut failures, GemPostProcessingStep::Nfts, self.nft.sync_wallet(wallet_id)).await;
        }
        failures
    }
}

async fn merge_update(store: &dyn GemTransactionStateStore, wallet_id: WalletId, transaction: Transaction, update: Result<TransactionUpdate, String>, now: DateTime) -> Result<Option<GemTransactionStateResult>, GemServiceError> {
    let update = match update {
        Ok(update) => update,
        Err(_) if rules::has_timed_out(&transaction, transaction.state, now) => TransactionUpdate::new_state(TransactionState::Failed),
        Err(msg) => return Err(GemServiceError::Gateway { msg }),
    };
    let transaction_id = match rules::new_hash(&update.changes) {
        Some(hash) => {
            let new_transaction_id = TransactionId::new(transaction.id.chain, hash.clone());
            store.update_transaction_hash(wallet_id.clone(), transaction.id.clone(), hash).await?;
            new_transaction_id
        }
        None => transaction.id.clone(),
    };
    let Some(current_state) = store.get_state(wallet_id.clone(), transaction_id.clone()).await? else {
        return Ok(None);
    };
    let next_state = match current_state.merged_with(update.state) {
        state if rules::has_timed_out(&transaction, state, now) => TransactionState::Failed,
        state => state,
    };
    let mut fields = rules::state_update(next_state, &update.changes, &transaction).map_err(GemServiceError::core)?;
    if current_state.is_completed() && !update.state.is_completed() {
        fields.metadata = None;
        fields.asset_ids = None;
    }
    if next_state == current_state && !fields.has_field_changes() {
        return Ok(Some(GemTransactionStateResult {
            transaction_id,
            state: current_state,
            failures: Vec::new(),
        }));
    }
    if !store.update_transaction(wallet_id, transaction_id.clone(), fields).await? {
        return Ok(None);
    }
    Ok(Some(GemTransactionStateResult {
        transaction_id,
        state: next_state,
        failures: Vec::new(),
    }))
}

#[async_trait]
impl GemTransactionUpdater for GemTransactionStateService {
    async fn update(&self, wallet_id: WalletId, transaction: Transaction) -> Result<Option<GemTransactionStateResult>, GemServiceError> {
        GemTransactionStateService::update(self, wallet_id, transaction).await
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::MemoryTransactionStateStore;
    use super::*;
    use crate::services::confirm::testkit::ConfirmTestkit;
    use crate::testkit::TestAlienProvider;
    use num_bigint::BigUint;
    use primitives::{AssetId, Chain, DurationExt, TransactionAssetValue, TransactionChange, TransactionMetadata, TransactionSwapMetadata, TransactionType, Wallet, asset_constants::BASE_USDC_ASSET_ID};
    use std::time::Duration;

    fn merge_polled_update(store: &MemoryTransactionStateStore, transaction: Transaction, update: Result<TransactionUpdate, String>, now: DateTime) -> Result<Option<GemTransactionStateResult>, GemServiceError> {
        futures::executor::block_on(merge_update(store, WalletId::mock(), transaction, update, now))
    }

    #[test]
    fn test_a_refund_is_saved_when_its_asset_cannot_be_enabled() {
        let request = include_str!("../../../../crates/swapper/src/relay/testdata/request_base_to_solana_refunded.json");
        let testkit = ConfirmTestkit::with_provider(Wallet::mock(), TestAlienProvider::with_json_by_path(200, &[("/v3?term=", request), ("/assets", "unavailable")]));
        let swap = TransactionSwapMetadata::from_provider_id(AssetId::from_chain(Chain::Base), 1u32.into(), AssetId::from_chain(Chain::Solana), 1u32.into(), Some("relay".to_string()));
        let transaction = Transaction {
            state: TransactionState::InTransit,
            metadata: serde_json::to_value(swap).ok(),
            ..Transaction::mock_swap()
        };
        testkit.transaction_store.states.lock().unwrap().push((transaction.id.clone(), TransactionState::InTransit));

        let result = futures::executor::block_on(testkit.transactions.update(testkit.wallet.id.clone(), transaction)).unwrap().unwrap();

        assert_eq!(result.state, TransactionState::Refunded);
        let updates = testkit.transaction_store.updates.lock().unwrap();
        assert!(updates[0].1.asset_ids.as_ref().unwrap().contains(&BASE_USDC_ASSET_ID));
    }

    #[test]
    fn test_in_transit_saves_metadata_and_keeps_polling() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![(TransactionId::mock("hash"), TransactionState::Pending)]);

        let result = merge_polled_update(
            &store,
            Transaction { created_at: now, ..Transaction::mock_swap() },
            Ok(TransactionUpdate::new(
                TransactionState::InTransit,
                vec![TransactionChange::Metadata(TransactionMetadata::Swap(Box::new(TransactionSwapMetadata {
                    to: TransactionAssetValue::new(AssetId::from_chain(Chain::Bitcoin), BigUint::parse_bytes(b"9900000000000000000", 10).unwrap()),
                    ..TransactionSwapMetadata::mock()
                })))],
            )),
            now,
        )
        .unwrap()
        .unwrap();

        assert_eq!(result.state, TransactionState::InTransit);
        let (_, saved) = store.updates.lock().unwrap()[0].clone();
        assert_eq!(saved.state, TransactionState::InTransit);
        assert!(saved.metadata.unwrap().contains("9900000000000000000"));
    }

    #[test]
    fn test_hash_change_renames_when_no_existing_row() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![(TransactionId::mock("hash"), TransactionState::Pending)]);

        let result = merge_polled_update(
            &store,
            Transaction { created_at: now, ..Transaction::mock_swap() },
            Ok(TransactionUpdate::new(TransactionState::InTransit, vec![TransactionChange::HashChange { old: "hash".into(), new: "new-hash".into() }])),
            now,
        )
        .unwrap()
        .unwrap();

        assert_eq!(result.transaction_id, TransactionId::mock("new-hash"));
        assert_eq!(store.hash_updates.lock().unwrap().as_slice(), &[(TransactionId::mock("hash"), TransactionId::mock("new-hash"))]);
        assert_eq!(store.updates.lock().unwrap()[0].0, TransactionId::mock("new-hash"));
    }

    #[test]
    fn test_hash_change_merges_into_existing_row_without_downgrade() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![(TransactionId::mock("hash"), TransactionState::Pending), (TransactionId::mock("new-hash"), TransactionState::Confirmed)]);

        let result = merge_polled_update(
            &store,
            Transaction { created_at: now, ..Transaction::mock_swap() },
            Ok(TransactionUpdate::new(TransactionState::InTransit, vec![TransactionChange::HashChange { old: "hash".into(), new: "new-hash".into() }])),
            now,
        )
        .unwrap()
        .unwrap();

        assert_eq!(result, GemTransactionStateResult::mock(TransactionId::mock("new-hash"), TransactionState::Confirmed));
        assert_eq!(store.deleted.lock().unwrap().as_slice(), &[]);
        assert_eq!(store.hash_updates.lock().unwrap().as_slice(), &[(TransactionId::mock("hash"), TransactionId::mock("new-hash"))]);
        assert_eq!(store.states.lock().unwrap().as_slice(), &[(TransactionId::mock("new-hash"), TransactionState::Confirmed)]);
        assert!(store.updates.lock().unwrap().is_empty());
    }

    #[test]
    fn test_hash_change_is_idempotent() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![(TransactionId::mock("hash"), TransactionState::Pending)]);
        for hash in ["hash", "new-hash", "new-hash"] {
            let result = merge_polled_update(
                &store,
                Transaction { created_at: now, ..Transaction::mock_swap() },
                Ok(TransactionUpdate::new(TransactionState::Confirmed, vec![TransactionChange::HashChange { old: "hash".into(), new: hash.into() }])),
                now,
            )
            .unwrap()
            .unwrap();

            assert_eq!(result.transaction_id, TransactionId::mock(hash));
            assert_eq!(result.state, TransactionState::Confirmed);
            assert_eq!(store.states.lock().unwrap().as_slice(), &[(TransactionId::mock(hash), TransactionState::Confirmed)]);
            assert_eq!(store.deleted.lock().unwrap().as_slice(), &[]);
        }
    }

    #[test]
    fn test_in_transit_is_not_downgraded_to_pending() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![(TransactionId::mock("hash"), TransactionState::InTransit)]);

        let result = merge_polled_update(
            &store,
            Transaction {
                state: TransactionState::InTransit,
                created_at: now,
                ..Transaction::mock_swap()
            },
            Ok(TransactionUpdate::new(TransactionState::Pending, vec![])),
            now,
        )
        .unwrap()
        .unwrap();

        assert_eq!(result.state, TransactionState::InTransit);
        assert!(store.updates.lock().unwrap().is_empty());
    }

    #[test]
    fn test_a_delayed_poll_merges_against_the_stored_state_not_its_own_snapshot() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![(TransactionId::mock("hash"), TransactionState::Confirmed)]);
        let polled = Transaction {
            state: TransactionState::Pending,
            created_at: now,
            ..Transaction::mock_swap()
        };

        let unchanged = merge_polled_update(&store, polled.clone(), Ok(TransactionUpdate::new(TransactionState::Pending, vec![])), now).unwrap().unwrap();

        assert_eq!(unchanged.state, TransactionState::Confirmed);
        assert!(store.updates.lock().unwrap().is_empty(), "a confirmed row is not written back to pending");

        let with_fee = merge_polled_update(&store, polled, Ok(TransactionUpdate::new(TransactionState::Pending, vec![TransactionChange::NetworkFee(BigUint::from(21000u32))])), now)
            .unwrap()
            .unwrap();

        assert_eq!(with_fee.state, TransactionState::Confirmed);
        let (_, saved) = store.updates.lock().unwrap()[0].clone();
        assert_eq!(saved.state, TransactionState::Confirmed, "late fields land on the stored state, not the snapshot's");
    }

    #[test]
    fn test_a_late_pending_answer_keeps_the_saved_refund() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![(TransactionId::mock("hash"), TransactionState::Refunded)]);
        let polled = Transaction {
            state: TransactionState::InTransit,
            created_at: now,
            ..Transaction::mock_swap()
        };
        let changes = vec![TransactionChange::Metadata(TransactionMetadata::Swap(Box::new(TransactionSwapMetadata::mock())))];

        let result = merge_polled_update(&store, polled, Ok(TransactionUpdate::new(TransactionState::InTransit, changes)), now).unwrap().unwrap();

        assert_eq!(result.state, TransactionState::Refunded);
        assert!(store.updates.lock().unwrap().is_empty());
    }

    #[test]
    fn test_removed_row_stops_polling() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![]);

        for changes in [vec![], vec![TransactionChange::HashChange { old: "hash".into(), new: "new-hash".into() }]] {
            let result = merge_polled_update(&store, Transaction { created_at: now, ..Transaction::mock_swap() }, Ok(TransactionUpdate::new(TransactionState::Confirmed, changes)), now).unwrap();

            assert_eq!(result, None);
        }
    }

    #[test]
    fn test_status_failure_fails_only_after_timeout() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![(TransactionId::mock("hash"), TransactionState::Pending)]);

        let fresh = merge_polled_update(&store, Transaction { created_at: now, ..Transaction::mock_swap() }, Err("offline".into()), now);
        assert!(matches!(fresh, Err(GemServiceError::Gateway { .. })));

        let stale = merge_polled_update(
            &store,
            Transaction {
                created_at: now - Duration::from_hours(2),
                ..Transaction::mock_swap()
            },
            Err("offline".into()),
            now,
        )
        .unwrap()
        .unwrap();
        assert_eq!(stale.state, TransactionState::Failed);
    }

    #[test]
    fn test_a_late_confirmed_deposit_moves_into_transit_instead_of_failing() {
        let now = DateTime::now();
        let store = MemoryTransactionStateStore::with(vec![(TransactionId::mock("hash"), TransactionState::Pending)]);
        let polled = Transaction {
            created_at: now - Duration::from_hours(2),
            ..Transaction::mock_swap()
        };

        let result = merge_polled_update(&store, polled, Ok(TransactionUpdate::new_state(TransactionState::InTransit)), now).unwrap().unwrap();

        assert_eq!(result.state, TransactionState::InTransit);
    }

    #[test]
    fn test_post_processing_by_state_transition() {
        let now = DateTime::now();
        let swap = Transaction { created_at: now, ..Transaction::mock_swap() };

        assert_eq!(rules::post_processing(&swap, TransactionState::Pending, TransactionState::Pending), None);
        assert_eq!(rules::post_processing(&swap, TransactionState::InTransit, TransactionState::InTransit), None);

        let in_transit = rules::post_processing(&swap, TransactionState::Pending, TransactionState::InTransit).unwrap();
        assert_eq!(in_transit.balance_asset_ids.len(), 2);
        assert!(in_transit.stake_chains.is_empty() && in_transit.earn_asset_ids.is_empty() && !in_transit.sync_nfts);

        let mut stake = Transaction { created_at: now, ..Transaction::mock_swap() };
        stake.transaction_type = TransactionType::StakeFreeze;
        stake.metadata = None;
        let completed = rules::post_processing(&stake, TransactionState::Pending, TransactionState::Confirmed).unwrap();
        assert_eq!(completed.stake_chains, vec![Chain::Ethereum]);
        assert_eq!(completed.balance_asset_ids, vec![AssetId::from_chain(Chain::Ethereum)]);

        let mut nft = stake.clone();
        nft.transaction_type = TransactionType::TransferNFT;
        assert!(rules::post_processing(&nft, TransactionState::Pending, TransactionState::Failed).unwrap().sync_nfts);

        let mut earn = stake;
        earn.transaction_type = TransactionType::EarnDeposit;
        let completed = rules::post_processing(&earn, TransactionState::Pending, TransactionState::Confirmed).unwrap();
        assert_eq!(completed.earn_asset_ids, vec![AssetId::from_chain(Chain::Ethereum)]);
        assert!(completed.stake_chains.is_empty());
    }

    #[test]
    fn test_a_same_chain_swap_in_transit_waits_for_its_provider() {
        let now = DateTime::now();
        let same_chain = Transaction {
            created_at: now - Duration::from_hours(2),
            metadata: serde_json::to_value(TransactionSwapMetadata {
                to: TransactionAssetValue::mock(AssetId::from_chain(Chain::Ethereum)),
                ..TransactionSwapMetadata::mock()
            })
            .ok(),
            ..Transaction::mock_swap()
        };

        assert!(!rules::has_timed_out(&same_chain, TransactionState::InTransit, now), "the provider is still working on it");
        assert!(rules::has_timed_out(&same_chain, TransactionState::Pending, now), "an unconfirmed deposit still times out with its network");
    }

    #[test]
    fn test_in_transit_timeout_uses_destination_chain() {
        let now = DateTime::now();
        let created_at = now - Duration::from_hours(2);

        assert_eq!(rules::destination_chain(&Transaction::mock_swap(), TransactionState::InTransit), Some(Chain::Bitcoin));
        assert!(
            !rules::has_timed_out(
                &Transaction {
                    created_at: now - Duration::days(10),
                    ..Transaction::mock_swap()
                },
                TransactionState::InTransit,
                now
            ),
            "past a same-chain week, still within the Bitcoin wait"
        );
        assert!(
            rules::has_timed_out(
                &Transaction {
                    created_at: now - Duration::days(43),
                    ..Transaction::mock_swap()
                },
                TransactionState::InTransit,
                now
            ),
            "past the Bitcoin wait"
        );
        assert!(rules::has_timed_out(&Transaction { created_at, ..Transaction::mock_swap() }, TransactionState::Pending, now));
        assert!(!rules::has_timed_out(&Transaction { created_at, ..Transaction::mock_swap() }, TransactionState::InTransit, now));
        assert!(!rules::has_timed_out(
            &Transaction {
                created_at: now - Duration::days(30),
                ..Transaction::mock_swap()
            },
            TransactionState::Confirmed,
            now
        ));
    }

    #[test]
    fn test_assets_to_enable_skips_hypercore_and_duplicates() {
        let swap = Transaction {
            id: TransactionId::mock("swap"),
            created_at: DateTime::now(),
            ..Transaction::mock_swap()
        };
        let hypercore = Transaction::mock_with_params(AssetId::from_chain(Chain::HyperCore), TransactionType::Transfer, BigUint::from(1u64));
        let asset_ids = rules::assets_to_enable(&[swap.clone(), swap, hypercore]);
        assert_eq!(asset_ids.len(), 2);
        assert!(asset_ids.contains(&AssetId::from_chain(Chain::Ethereum)));
        assert!(asset_ids.contains(&AssetId::from_chain(Chain::Bitcoin)));
    }
}
