pub mod rules;
#[cfg(test)]
pub(crate) mod testkit;

use crate::services::error::GemServiceError;
use std::sync::Arc;

use primitives::{DateTime, Wallet, WalletId};

pub use crate::services::wallet_preferences::GemDiscoveryStep;

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::services::balance::GemBalanceService;
use crate::services::transactions::GemTransactionsService;
use crate::services::wallet::rules as wallet_rules;
use crate::services::wallet_preferences::GemWalletPreferencesService;
use crate::services::wallet_session::GemWalletSessionService;

#[derive(uniffi::Object)]
pub struct GemAssetDiscoveryService {
    api: Arc<GemDeviceApiClient>,
    balance: Arc<GemBalanceService>,
    transactions: Arc<GemTransactionsService>,
    session: Arc<GemWalletSessionService>,
    preferences: Arc<GemWalletPreferencesService>,
}

#[uniffi::export]
impl GemAssetDiscoveryService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemDeviceApiClient>, balance: Arc<GemBalanceService>, transactions: Arc<GemTransactionsService>, session: Arc<GemWalletSessionService>, preferences: Arc<GemWalletPreferencesService>) -> Self {
        Self {
            api,
            balance,
            transactions,
            session,
            preferences,
        }
    }
}

impl GemAssetDiscoveryService {
    pub async fn refresh(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        let wallet = self.session.get_wallet(wallet_id.clone()).await?;
        if wallet.as_ref().is_some_and(|wallet| wallet_rules::is_new_wallet(&wallet.source, self.preferences.get_assets_timestamp(wallet_id.clone()) > 0)) {
            return self.preferences.set_assets_timestamp(wallet_id, DateTime::now().timestamp() as u64);
        }
        let (balances, assets, transactions) = futures::join!(self.balance.update_enabled_balances(wallet_id.clone()), self.sync_assets(wallet), self.sync_transactions(wallet_id));
        balances?;
        assets?;
        transactions
    }

    async fn sync_assets(&self, wallet: Option<Wallet>) -> Result<(), GemServiceError> {
        let Some(wallet) = wallet else {
            return Ok(());
        };
        let wallet_id = wallet.id.clone();
        let from_timestamp = self.preferences.get_assets_timestamp(wallet_id.clone());
        let timestamp = DateTime::now().timestamp() as u64;
        let asset_ids = self.api.client.get_assets_list(wallet_id.id(), from_timestamp).await.map_err(GemApiError::from)?;
        let asset_ids = rules::discoverable_asset_ids(asset_ids, &wallet.accounts);
        if !asset_ids.is_empty() {
            self.balance.enable_assets(wallet_id.clone(), asset_ids.clone()).await?;
        }
        self.preferences.set_assets_timestamp(wallet_id.clone(), timestamp)?;
        self.preferences.set_initial_load_completed(wallet_id, GemDiscoveryStep::Assets)?;
        Ok(())
    }

    async fn sync_transactions(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        if self.preferences.is_initial_load_completed(wallet_id.clone(), GemDiscoveryStep::Transactions) {
            return Ok(());
        }
        self.transactions.sync_wallet(wallet_id.clone(), None).await?;
        self.preferences.set_initial_load_completed(wallet_id, GemDiscoveryStep::Transactions)
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::testkit::DiscoveryTestkit;
    use crate::testkit::TestAlienProvider;

    #[test]
    fn test_refresh_runs_the_balance_assets_and_transactions_steps_and_reports_the_first_failure() {
        block_on(async {
            let testkit = DiscoveryTestkit::with_status(503);

            assert!(testkit.discovery.refresh(testkit.wallet_id.clone()).await.is_err());

            let paths = testkit.provider.requested_paths();
            for expected in ["devices/assets", "devices/transactions"] {
                assert!(paths.iter().any(|path| path.contains(expected)), "{expected} never ran: {paths:?}");
            }
            assert!(!paths.iter().any(|path| path.contains("devices/nft-assets")), "discover waited on NFTs: {paths:?}");
        })
    }

    #[test]
    fn test_a_completed_step_is_not_loaded_again() {
        block_on(async {
            let testkit = DiscoveryTestkit::with_response(TestAlienProvider::with_json_by_path(200, &[("devices/transactions", r#"{"transactions":[],"addressNames":[]}"#), ("devices/", "[]")]));

            testkit.discovery.refresh(testkit.wallet_id.clone()).await.unwrap();
            let first = testkit.provider.requested_paths().len();
            testkit.discovery.refresh(testkit.wallet_id.clone()).await.unwrap();
            let second = testkit.provider.requested_paths();

            assert_eq!(second.len(), first + 1, "a completed step loaded again: {second:?}");
            assert!(second.last().unwrap().contains("devices/assets"));
        })
    }

    #[test]
    fn test_the_assets_step_records_its_timestamp_once_the_list_arrives() {
        block_on(async {
            let testkit = DiscoveryTestkit::with_response(TestAlienProvider::with_json_by_path(200, &[("devices/transactions", r#"{"transactions":[],"addressNames":[]}"#), ("devices/", "[]")]));

            assert_eq!(testkit.wallet_preferences.get_assets_timestamp(testkit.wallet_id.clone()), 0);

            testkit.discovery.refresh(testkit.wallet_id.clone()).await.unwrap();

            assert!(testkit.wallet_preferences.get_assets_timestamp(testkit.wallet_id.clone()) > 0);
        })
    }
}
