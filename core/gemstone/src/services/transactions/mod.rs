pub mod details;
pub mod filter;
pub mod model;
pub mod rules;

use crate::lightning::SESSIONS;
use crate::models::state::GemLoadState;
use crate::services::error::GemServiceError;
use crate::services::transaction_state::GemTransactionStateStore;
use gem_spark::provider::transactions_mapper::map_payment;
use primitives::{AssetId, Chain, DateTime, Transaction, TransactionId, Wallet, WalletId};
use std::sync::Arc;

pub use details::GemTransactionDetailsService;
pub use model::{
    GemAmountSign, GemSwapAgain, GemSwapProgress, GemSwapProgressStep, GemTransactionAmount, GemTransactionDetailRow, GemTransactionDetailRows, GemTransactionFilter, GemTransactionHeader, GemTransactionHeaderAction,
    GemTransactionHeaderKind, GemTransactionParticipantRole, GemTransactionRow, GemTransactionRowSubtitle, GemTransactionRowValue, GemTransactionStateTone, GemTransactionStatus, GemTransactionTitle,
};

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::services::assets::GemAssetsService;
use crate::services::balance::GemBalanceService;
use crate::services::chain::rules as chain_rules;
use crate::services::name::GemNameService;
use crate::services::swap::GemSwapPair;
use crate::services::transaction_state::GemTransactionStatusService;
use crate::services::wallet_preferences::GemWalletPreferencesService;
use crate::services::wallet_session::GemWalletSessionService;

#[derive(uniffi::Object)]
pub struct GemTransactionsService {
    api: Arc<GemDeviceApiClient>,
    assets: Arc<GemAssetsService>,
    balance: Arc<GemBalanceService>,
    store: Arc<dyn GemTransactionStateStore>,
    names: Arc<GemNameService>,
    wallet_preferences: Arc<GemWalletPreferencesService>,
    session: Arc<GemWalletSessionService>,
    transaction_status: Arc<dyn GemTransactionStatusService>,
}

#[uniffi::export]
pub fn transaction_swap_pair(transaction: Transaction) -> Option<GemSwapPair> {
    transaction.swap_metadata().map(|metadata| GemSwapPair {
        from_asset_id: metadata.from_asset,
        to_asset_id: metadata.to_asset,
    })
}

#[uniffi::export]
impl GemTransactionsService {
    #[uniffi::constructor]
    pub fn new(
        api: Arc<GemDeviceApiClient>,
        assets: Arc<GemAssetsService>,
        balance: Arc<GemBalanceService>,
        store: Arc<dyn GemTransactionStateStore>,
        names: Arc<GemNameService>,
        wallet_preferences: Arc<GemWalletPreferencesService>,
        session: Arc<GemWalletSessionService>,
        transaction_status: Arc<dyn GemTransactionStatusService>,
    ) -> Self {
        Self {
            api,
            assets,
            balance,
            store,
            names,
            wallet_preferences,
            session,
            transaction_status,
        }
    }

    pub fn filter_chains(&self, wallet: Wallet) -> Vec<Chain> {
        chain_rules::wallet_chains_by_rank(&wallet)
    }

    pub async fn load_transaction(&self, wallet_id: WalletId, transaction_id: TransactionId) -> GemLoadState {
        GemLoadState::of(&self.wallet_transaction(wallet_id, transaction_id).await)
    }

    pub async fn refresh(&self, asset_id: Option<AssetId>) -> GemLoadState {
        GemLoadState::of(&self.sync(asset_id).await)
    }
}

impl GemTransactionsService {
    pub async fn save_transactions(&self, wallet_id: WalletId, transactions: Vec<Transaction>) -> Result<(), GemServiceError> {
        self.store.add_transactions(wallet_id, transactions).await
    }

    async fn sync(&self, asset_id: Option<AssetId>) -> Result<(), GemServiceError> {
        self.sync_wallet(self.session.current_wallet_id()?, asset_id).await
    }

    pub async fn sync_wallet(&self, wallet_id: WalletId, asset_id: Option<AssetId>) -> Result<(), GemServiceError> {
        match asset_id.as_ref().map(|asset_id| asset_id.chain) {
            Some(chain) if !chain.is_indexed() => return self.sync_lightning(wallet_id).await,
            Some(_) => {}
            None => {
                let _ = self.sync_lightning(wallet_id.clone()).await;
            }
        }
        let from_timestamp = self.wallet_preferences.get_transactions_timestamp(wallet_id.clone(), asset_id.clone());
        let timestamp = DateTime::now().timestamp() as u64;
        let response = self.api.client.get_transactions(wallet_id.id(), asset_id.as_ref().map(ToString::to_string), from_timestamp).await.map_err(GemApiError::from)?;

        self.save_api_transactions(wallet_id.clone(), response.transactions).await?;
        self.names.save_names(response.address_names).await?;
        self.wallet_preferences.set_transactions_timestamp(wallet_id, asset_id, timestamp)?;
        Ok(())
    }

    async fn wallet_transaction(&self, wallet_id: WalletId, transaction_id: TransactionId) -> Result<Transaction, GemServiceError> {
        if let Some(stored) = self.store.get_transaction(wallet_id.clone(), transaction_id.clone()).await? {
            return Ok(stored.transaction);
        }
        let transaction = self.api.client.get_transaction(wallet_id.id(), transaction_id.to_string()).await.map_err(GemApiError::from)?;
        self.save_api_transactions(wallet_id, vec![transaction.clone()]).await?;
        Ok(transaction)
    }

    pub(crate) async fn sync_lightning(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        let Some(account) = self.session.get_wallet(wallet_id.clone()).await?.and_then(|wallet| wallet.account(Chain::Lightning).cloned()) else {
            return Ok(());
        };
        let asset_id = Some(AssetId::from_chain(Chain::Lightning));
        let from_timestamp = self.wallet_preferences.get_transactions_timestamp(wallet_id.clone(), asset_id.clone());
        let payments = match SESSIONS.payments_since(&account.address, from_timestamp).await {
            Ok(payments) => payments,
            Err(GemServiceError::Cancelled) => return Ok(()),
            Err(error) => return Err(error),
        };
        let transactions = payments.iter().map(|payment| map_payment(&account.address, payment)).collect();
        self.save_transactions(wallet_id.clone(), transactions).await?;
        let Some(timestamp) = payments.iter().map(|payment| payment.created_at.timestamp().max(0) as u64).max() else {
            return Ok(());
        };
        self.wallet_preferences.set_transactions_timestamp(wallet_id, asset_id, timestamp)
    }

    async fn save_api_transactions(&self, wallet_id: WalletId, transactions: Vec<Transaction>) -> Result<(), GemServiceError> {
        let new_asset_ids = self.assets.sync_missing_assets(rules::transaction_asset_ids(&transactions)).await?;
        if !new_asset_ids.is_empty() {
            self.balance.add_missing_balances(wallet_id.clone(), new_asset_ids).await?;
        }
        let pending = rules::pending_transactions(&transactions);
        self.store.add_transactions(wallet_id.clone(), transactions).await?;
        if !pending.is_empty() {
            self.transaction_status.track(wallet_id, pending);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::asset_discovery::testkit::DiscoveryTestkit;
    use crate::services::transaction_state::GemPendingTransaction;
    use crate::testkit::TestAlienProvider;
    use futures::executor::block_on;
    use primitives::{Chain, TransactionState, TransactionSwapMetadata};

    fn load_transaction(provider: TestAlienProvider, stored: Option<Transaction>, transaction_id: TransactionId) -> (GemLoadState, DiscoveryTestkit) {
        let wallet = Wallet::mock();
        let testkit = DiscoveryTestkit::with_provider(Arc::new(provider), wallet.clone());
        if let Some(transaction) = stored {
            testkit.transaction_store.pending.lock().unwrap().push(GemPendingTransaction { wallet_id: wallet.id.clone(), transaction });
        }
        let state = block_on(testkit.transactions.load_transaction(wallet.id, transaction_id));
        (state, testkit)
    }

    #[test]
    fn test_loading_a_stored_transaction_asks_no_server() {
        let stored = Transaction::mock();
        let (state, testkit) = load_transaction(TestAlienProvider::with_status(500), Some(stored.clone()), stored.id);

        assert_eq!(state, GemLoadState::Data);
        assert!(!testkit.provider.requested_paths().iter().any(|path| path.contains("/v1/devices/transactions/")));
    }

    #[test]
    fn test_loading_a_transaction_the_wallet_lacks_stores_what_the_server_returns() {
        let transaction = Transaction {
            state: TransactionState::Pending,
            ..Transaction::mock()
        };
        let path = format!("/v1/devices/transactions/{}", transaction.id);
        let provider = TestAlienProvider::with_json_by_path(200, &[(path.as_str(), &serde_json::to_string(&transaction).unwrap())]);
        let (state, testkit) = load_transaction(provider, None, transaction.id.clone());

        assert_eq!(state, GemLoadState::Data);
        assert_eq!(*testkit.transaction_store.added.lock().unwrap(), vec![(Wallet::mock().id, vec![transaction.clone()])]);
        assert_eq!(*testkit.transaction_status.tracked.lock().unwrap(), vec![vec![transaction]], "a pending transaction is tracked once it is stored");
    }

    #[test]
    fn test_a_transaction_the_server_does_not_return_reports_an_error_and_stores_nothing() {
        let (state, testkit) = load_transaction(TestAlienProvider::with_status(404), None, Transaction::mock().id);

        let GemLoadState::Error { .. } = state else { panic!("{state:?}") };
        assert!(testkit.transaction_store.added.lock().unwrap().is_empty());
    }

    #[test]
    fn test_a_swap_leg_the_build_cannot_read_leaves_the_transaction_without_a_pair() {
        let swap = Transaction::mock_swap();
        assert_eq!(
            transaction_swap_pair(swap.clone()),
            Some(GemSwapPair {
                from_asset_id: TransactionSwapMetadata::mock().from_asset,
                to_asset_id: TransactionSwapMetadata::mock().to_asset,
            })
        );
        let unreadable = Transaction {
            metadata: Some(serde_json::json!({ "fromAsset": "gemchain", "toAsset": Chain::Ethereum.as_ref() })),
            ..swap
        };
        assert_eq!(transaction_swap_pair(unreadable), None);
    }
}
