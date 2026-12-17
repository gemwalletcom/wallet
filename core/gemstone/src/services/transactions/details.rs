use std::sync::Arc;

use primitives::{TransactionExtended, WalletType};

use super::model::GemTransactionDetailRows;
use super::rules;
use crate::services::explorer::GemExplorerService;
use crate::services::preferences::GemPreferencesService;

#[derive(uniffi::Object)]
pub struct GemTransactionDetailsService {
    explorer: Arc<GemExplorerService>,
    preferences: Arc<GemPreferencesService>,
}

#[uniffi::export]
impl GemTransactionDetailsService {
    #[uniffi::constructor]
    pub fn new(explorer: Arc<GemExplorerService>, preferences: Arc<GemPreferencesService>) -> Self {
        Self { explorer, preferences }
    }

    pub fn detail_rows(&self, transaction: TransactionExtended, wallet_type: WalletType) -> GemTransactionDetailRows {
        let chain = transaction.transaction.asset_id.chain;
        let participant = rules::participant(&transaction, |address| self.explorer.get_address_url(chain, address.to_string()));
        let explorer = self.explorer.transaction_link(&transaction.transaction);
        rules::detail_rows(&transaction, wallet_type, participant, explorer, self.preferences.get_currency())
    }
}
