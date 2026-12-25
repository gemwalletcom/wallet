use std::sync::Arc;

use gem_spark::{LIGHTNING_SCHEME, LightningWallet, PartnerHeaders, decode_invoice};
use primitives::time::unix_timestamp;
use primitives::{AddressFormatStyle, AssetId, Chain, DateTime, WalletId};

use super::model::{GemLightningReceive, GemLightningReceiveState};
use super::runtime::run;
use super::sessions::{LightningAccounts, SESSIONS, account_key_name};
use crate::address_formatter::format_address;
use crate::alien::{AlienProvider, new_alien_client};
use crate::config::public::API_URL;
use crate::keystore::{GemKeystore, decode_password, keystore_id_for_wallet};
use crate::models::copy::{GemCopy, GemCopyKind};
use crate::services::balance::GemBalanceService;
use crate::services::error::{GemServiceError, required_account};
use crate::services::preferences::GemSecureStore;
use crate::services::transactions::GemTransactionsService;
use crate::services::wallet::GemKeystorePassword;
use crate::services::wallet_preferences::GemWalletPreferencesService;
use crate::services::wallet_session::GemWalletSessionService;

#[derive(uniffi::Object)]
pub struct GemLightningService {
    keystore: Arc<GemKeystore>,
    password: Arc<dyn GemKeystorePassword>,
    secure: Arc<dyn GemSecureStore>,
    balances: Arc<GemBalanceService>,
    transactions: Arc<GemTransactionsService>,
    session: Arc<GemWalletSessionService>,
}

#[uniffi::export]
impl GemLightningService {
    #[uniffi::constructor]
    pub fn new(
        provider: Arc<dyn AlienProvider>,
        keystore: Arc<GemKeystore>,
        password: Arc<dyn GemKeystorePassword>,
        secure: Arc<dyn GemSecureStore>,
        preferences: Arc<GemWalletPreferencesService>,
        balances: Arc<GemBalanceService>,
        transactions: Arc<GemTransactionsService>,
        session: Arc<GemWalletSessionService>,
    ) -> Self {
        SESSIONS.set_accounts(LightningAccounts {
            secure: secure.clone(),
            preferences,
            session: session.clone(),
            partner: Arc::new(PartnerHeaders::new(new_alien_client(API_URL.to_string(), provider))),
        });
        Self {
            keystore,
            password,
            secure,
            balances,
            transactions,
            session,
        }
    }

    pub async fn open_enabled(&self) -> Result<(), GemServiceError> {
        let Some(wallet) = self.session.get_current_wallet().await? else {
            return Ok(());
        };
        let Some(account) = wallet.account(Chain::Lightning) else {
            return Ok(());
        };
        if !self.balances.is_asset_enabled(wallet.id.clone(), AssetId::from_chain(Chain::Lightning)).await? {
            return Ok(());
        }
        let lightning = SESSIONS.wallet(&account.address).await?;
        let _ = run(async move { lightning.sync().await }).await;
        let _ = self.update_wallet(wallet.id).await;
        Ok(())
    }

    pub async fn receive(&self, wallet_id: WalletId) -> Result<GemLightningReceive, GemServiceError> {
        let wallet = self.wallet(wallet_id.clone()).await?;
        let (invoice, enabled) = futures::join!(run(async move { wallet.create_invoice().await }), self.balances.enable_assets(wallet_id, vec![AssetId::from_chain(Chain::Lightning)]));
        enabled?;
        let invoice = invoice?;
        lightning_receive(invoice)
    }

    pub async fn receive_state(&self, wallet_id: WalletId, invoice: String) -> Result<GemLightningReceiveState, GemServiceError> {
        let wallet = self.wallet(wallet_id.clone()).await?;
        let expires_at = decode_invoice(&invoice)?.expires_at;
        let received = run(async move {
            wallet.sync().await?;
            Ok(wallet.payments().await?.iter().any(|payment| payment.receives(&invoice)))
        })
        .await?;
        if received {
            self.update_wallet(wallet_id).await?;
        }
        Ok(receive_state(received, expires_at, unix_timestamp()))
    }
}

impl GemLightningService {
    pub(crate) async fn set_assets_enabled(&self, wallet_id: WalletId, asset_ids: Vec<AssetId>, enabled: bool) -> Result<(), GemServiceError> {
        if !enabled || !asset_ids.contains(&AssetId::from_chain(Chain::Lightning)) {
            return self.balances.set_assets_enabled(wallet_id, asset_ids, enabled).await;
        }
        match self.store_key(&wallet_id) {
            Ok(()) => {}
            Err(GemServiceError::Cancelled) => return self.balances.enable_assets(wallet_id, asset_ids).await,
            Err(error) => return Err(error),
        }
        self.balances.set_assets_enabled(wallet_id, asset_ids, true).await?;
        let _ = self.open_enabled().await;
        Ok(())
    }

    pub(crate) async fn set_asset_pinned(&self, wallet_id: WalletId, asset_id: AssetId, pinned: bool) -> Result<(), GemServiceError> {
        if pinned && asset_id.chain == Chain::Lightning {
            match self.store_key(&wallet_id) {
                Ok(()) | Err(GemServiceError::Cancelled) => {}
                Err(error) => return Err(error),
            }
        }
        self.balances.set_asset_pinned(wallet_id, asset_id, pinned).await
    }

    async fn wallet(&self, wallet_id: WalletId) -> Result<Arc<LightningWallet>, GemServiceError> {
        let address = required_account(&self.session.require_wallet(wallet_id.clone()).await?, Chain::Lightning)?.address;
        self.store_key(&wallet_id)?;
        SESSIONS.wallet(&address).await
    }

    fn store_key(&self, wallet_id: &WalletId) -> Result<(), GemServiceError> {
        let keystore_id = keystore_id_for_wallet(wallet_id.id());
        let key = account_key_name(wallet_id);
        if self.secure.get(key.clone())?.is_none() {
            let account = self.keystore.lightning_account_key(&keystore_id, decode_password(&self.password.get_password(false)?))?;
            self.secure.set(key, account.encode())?;
        }
        Ok(())
    }

    async fn update_wallet(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        let lightning = vec![AssetId::from_chain(Chain::Lightning)];
        let (balances, transactions) = futures::join!(self.balances.update(wallet_id.clone(), lightning), self.transactions.sync_lightning(wallet_id));
        balances?;
        transactions
    }
}

fn lightning_receive(invoice: String) -> Result<GemLightningReceive, GemServiceError> {
    Ok(GemLightningReceive {
        qr: format!("{LIGHTNING_SCHEME}{invoice}").to_uppercase(),
        expires_at: DateTime::from_timestamp(decode_invoice(&invoice)?.expires_at as i64),
        copy: GemCopy {
            kind: GemCopyKind::Plain,
            display: format_address(&invoice, Some(Chain::Lightning), AddressFormatStyle::Short),
            value: invoice,
        },
    })
}

fn receive_state(received: bool, expires_at: u64, now: u64) -> GemLightningReceiveState {
    match received {
        true => GemLightningReceiveState::Received,
        false if expires_at <= now => GemLightningReceiveState::Expired,
        false => GemLightningReceiveState::Pending,
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::*;
    use crate::lightning::testkit::LightningTestkit;
    use crate::services::balance::rules::{enabled_configuration, pinned_configuration};

    #[test]
    fn test_enable_stores_the_key_before_the_balance_needs_it() {
        let testkit = LightningTestkit::new();

        let result = block_on(testkit.service.set_assets_enabled(testkit.wallet.id.clone(), vec![AssetId::from_chain(Chain::Lightning)], true));

        assert!(result.is_err(), "the balance refresh read the stored key");
        assert_eq!(*testkit.secure.keys.lock().unwrap(), vec![account_key_name(&testkit.wallet.id)]);
    }

    #[test]
    fn test_enable_while_locked_still_shows_the_coin() {
        let testkit = LightningTestkit::new();
        *testkit.wallets.passwords.error.lock().unwrap() = Some(GemServiceError::Cancelled);

        block_on(testkit.service.set_assets_enabled(testkit.wallet.id.clone(), vec![AssetId::from_chain(Chain::Lightning)], true)).unwrap();

        assert!(testkit.secure.keys.lock().unwrap().is_empty());
        assert_eq!(
            *testkit.discovery.balances.configuration_writes.lock().unwrap(),
            vec![(vec![AssetId::from_chain(Chain::Lightning)], enabled_configuration(true))]
        );
    }

    #[test]
    fn test_enable_reports_a_key_it_cannot_derive() {
        let testkit = LightningTestkit::new();
        testkit.wallets.lock_out(&testkit.wallet);

        assert!(block_on(testkit.service.set_assets_enabled(testkit.wallet.id.clone(), vec![AssetId::from_chain(Chain::Lightning)], true)).is_err());
        assert!(testkit.discovery.balances.configuration_writes.lock().unwrap().is_empty());
    }

    #[test]
    fn test_pinning_stores_the_key_and_pins_when_the_refresh_fails() {
        let testkit = LightningTestkit::new();

        block_on(testkit.service.set_asset_pinned(testkit.wallet.id.clone(), AssetId::from_chain(Chain::Lightning), true)).unwrap();

        assert_eq!(*testkit.secure.keys.lock().unwrap(), vec![account_key_name(&testkit.wallet.id)]);
        assert_eq!(
            *testkit.discovery.balances.configuration_writes.lock().unwrap(),
            vec![
                (vec![AssetId::from_chain(Chain::Lightning)], enabled_configuration(true)),
                (vec![AssetId::from_chain(Chain::Lightning)], pinned_configuration(true)),
            ]
        );
    }

    #[test]
    fn test_lightning_receive_carries_the_invoice_and_its_expiry() {
        let invoice = include_str!("../../../crates/gem_spark/testdata/invoice_amountless.txt").trim();
        let receive = lightning_receive(invoice.to_string()).unwrap();

        assert_eq!(receive.copy.value, invoice);
        assert_eq!(receive.qr, format!("LIGHTNING:{}", invoice.to_uppercase()));
        assert_eq!(receive.expires_at.timestamp() as u64, decode_invoice(invoice).unwrap().expires_at);
        assert!(lightning_receive("lnbc1invalid".to_string()).is_err());
    }

    #[test]
    fn test_receive_state() {
        assert_eq!(receive_state(true, 100, 200), GemLightningReceiveState::Received);
        assert_eq!(receive_state(false, 100, 100), GemLightningReceiveState::Expired);
        assert_eq!(receive_state(false, 100, 99), GemLightningReceiveState::Pending);
    }
}
