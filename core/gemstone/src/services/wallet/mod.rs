pub mod error;
pub mod model;
pub mod password;
pub mod rules;
pub mod store;
pub mod verify_phrase;
impl GemWalletService {
    fn migrate_wallet_password(&self, wallet: &Wallet, password: &str, shared: &str) -> Result<bool, GemServiceError> {
        let keystore_id = keystore_id_for_wallet(wallet.id.id());
        if !self.keystore.exists(keystore_id.clone())? {
            return Ok(false);
        }
        let shared_bytes = decode_password(shared);
        let rekeyed = password != shared && !self.keystore.opens_with(keystore_id.clone(), shared_bytes.clone());
        if rekeyed {
            self.keystore.change_password(keystore_id.clone(), decode_password(password), shared_bytes.clone())?;
            if !self.keystore.opens_with(keystore_id, shared_bytes) {
                return Err(GemServiceError::Core {
                    msg: "did not accept the shared password".to_string(),
                });
            }
        }
        self.password.delete_wallet_password(wallet.id.clone())?;
        Ok(rekeyed)
    }
}

#[cfg(test)]
pub(crate) mod testkit;

use std::sync::Arc;

use gem_hypercore::agent::Agent;
use gem_keystore::Mnemonic;
use primitives::{Chain, ChainAsset, NFTData, Wallet, WalletId, WalletSource, WalletType};

use crate::gateway::SecureStoreWrapper;
use crate::keystore::decode_password;
use crate::keystore::{GemImportType, GemKeystore, GemWalletImport, keystore_id_for_wallet};
use crate::lightning::{SESSIONS, account_key_name};
use crate::models::state::GemListPhase;
use crate::services::avatar::GemAvatarService;
use crate::services::empty_state::{GemEmptyStateKind, screen_empty_state};
use crate::services::error::{GemServiceError, required_account};
use crate::services::explorer::GemExplorerService;
use crate::services::file::GemFileStore;
use crate::services::localization::GemLocalizedText;
use crate::services::name::GemNameService;
use crate::services::nft::model::GemNftList;
use crate::services::nft::rules as nft_rules;
use crate::services::preferences::{GemPreferencesService, GemSecureStore};
use crate::services::wallet_preferences::GemWalletPreferencesService;
use crate::services::wallet_session::GemWalletSessionService;

pub use error::GemWalletImportError;
pub use model::{GemAvatarList, GemPrivateKeyAccount, GemWalletDeletion, GemWalletDetails, GemWalletImportKind, GemWalletImportRequest, GemWalletImportResult, GemWalletImportScreen, GemWalletImportType, GemWalletSecret};
pub use password::{GemKeystoreAuthentication, GemKeystorePassword};
pub use store::GemWalletStore;
pub use verify_phrase::{GemVerifyPhraseSession, GemVerifyPhraseSetup};

const SETUP_CHAINS_WALLETS_LIMIT: usize = 25;

#[derive(Default)]
pub struct SetupChainsOutcome {
    pub wallets: Vec<Wallet>,
    pub failures: Vec<(WalletId, GemServiceError)>,
}

#[derive(uniffi::Object)]
pub struct GemWalletService {
    keystore: Arc<GemKeystore>,
    password: Arc<dyn GemKeystorePassword>,
    store: Arc<dyn GemWalletStore>,
    session: Arc<GemWalletSessionService>,
    app_preferences: Arc<GemPreferencesService>,
    files: Arc<dyn GemFileStore>,
    preferences: Arc<GemWalletPreferencesService>,
    explorer: Arc<GemExplorerService>,
    names: Arc<GemNameService>,
    avatar: Arc<GemAvatarService>,
    secure_preferences: Arc<dyn GemSecureStore>,
}

#[uniffi::export]
impl GemWalletService {
    #[uniffi::constructor]
    pub fn new(
        keystore: Arc<GemKeystore>,
        password: Arc<dyn GemKeystorePassword>,
        store: Arc<dyn GemWalletStore>,
        session: Arc<GemWalletSessionService>,
        app_preferences: Arc<GemPreferencesService>,
        files: Arc<dyn GemFileStore>,
        preferences: Arc<GemWalletPreferencesService>,
        explorer: Arc<GemExplorerService>,
        names: Arc<GemNameService>,
        avatar: Arc<GemAvatarService>,
        secure_preferences: Arc<dyn GemSecureStore>,
    ) -> Self {
        Self {
            keystore,
            password,
            store,
            session,
            app_preferences,
            files,
            preferences,
            explorer,
            names,
            avatar,
            secure_preferences,
        }
    }

    pub fn current_wallet_id(&self) -> Result<Option<WalletId>, GemServiceError> {
        self.session.get_current_wallet_id()
    }

    pub fn set_current_wallet_id(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        self.session.set_current_wallet_id(Some(wallet_id))
    }

    pub fn wallet_details(&self, wallet: Wallet) -> GemWalletDetails {
        rules::details(&wallet, |chain, address| self.explorer.get_address_url(chain, address))
    }

    pub fn create_wallet(&self) -> Result<Vec<String>, GemServiceError> {
        Ok(Mnemonic::generate(12).map_err(GemServiceError::core)?.to_vec())
    }

    pub async fn default_wallet_name(&self, chain: Option<Chain>) -> Result<GemLocalizedText, GemServiceError> {
        let index = rules::next_wallet_index(&self.store.get_wallets().await?);
        Ok(match chain {
            Some(chain) => GemLocalizedText::WalletDefaultNameChain {
                network_name: ChainAsset::from_chain(chain).network_name,
                index,
            },
            None => GemLocalizedText::WalletDefaultName { index },
        })
    }

    pub fn verify_phrase_setup(&self, words: Vec<String>) -> GemVerifyPhraseSetup {
        GemVerifyPhraseSetup::new(words)
    }

    pub fn import_screen(&self, chain: Option<Chain>) -> GemWalletImportScreen {
        rules::import_screen(chain)
    }

    pub async fn import_wallet(&self, request: GemWalletImportRequest) -> Result<GemWalletImportResult, GemServiceError> {
        let import = rules::import_request(request.kind, request.chain, &request.input, request.name_record.as_ref())?;
        let name = rules::import_name(request.name_record.as_ref(), &request.default_name);
        let result = self.store_import(name, import, request.source).await?;
        if let GemWalletImportResult::New { wallet } = &result {
            self.session.set_current_wallet_id(Some(wallet.id.clone()))?;
        }
        Ok(result)
    }

    pub async fn delete_wallet(&self, wallet_id: WalletId) -> Result<GemWalletDeletion, GemServiceError> {
        let wallet = self.wallet(wallet_id.clone()).await?;
        if wallet.wallet_type != WalletType::View {
            self.remove_hypercore_agents(&wallet).await?;
            let address = wallet.account(Chain::Lightning).map(|account| account.address.as_str());
            SESSIONS
                .close_and_remove(address, || {
                    if address.is_some() {
                        self.secure_preferences.remove(account_key_name(&wallet.id))?;
                    }
                    Ok(self.keystore.delete_wallet_secrets(wallet.id.id(), rules::legacy_keystore_id(&wallet))?)
                })
                .await?;
        }
        self.store.delete_wallet(wallet.id.clone()).await?;
        self.names.delete_names(rules::wallet_address_names(&wallet)).await?;
        if let Some(image_url) = wallet.image_url.clone() {
            self.files.remove(image_url)?;
        }
        self.preferences.delete_preferences(wallet.id.clone())?;
        let remaining = self.store.get_wallets().await?;
        if remaining.is_empty() || self.session.get_current_wallet_id()? == Some(wallet.id) {
            self.session.set_current_wallet_id(rules::next_current_wallet(&remaining))?;
        }
        self.invalidate_subscriptions()?;
        Ok(match remaining.is_empty() {
            true => GemWalletDeletion::LastWalletDeleted,
            false => GemWalletDeletion::WalletsRemaining,
        })
    }

    pub async fn export_secret(&self, wallet_id: WalletId) -> Result<GemWalletSecret, GemServiceError> {
        let wallet = self.wallet(wallet_id.clone()).await?;
        let keystore_id = keystore_id_for_wallet(wallet.id.id());
        let password = decode_password(&self.password.get_password(false)?);
        match rules::secret_export(&wallet) {
            rules::SecretExport::Words => Ok(GemWalletSecret::Words {
                words: self.keystore.export_recovery_phrase(keystore_id, password)?,
            }),
            rules::SecretExport::PrivateKey(account) => Ok(GemWalletSecret::PrivateKey {
                scope: rules::private_key_scope(&wallet, account.chain),
                key: self.keystore.export_private_key(keystore_id, account, password)?,
            }),
            rules::SecretExport::None => Err(GemServiceError::Core {
                msg: format!("wallet {} keeps no secret", wallet.id.id()),
            }),
        }
    }

    pub async fn private_key_accounts(&self, wallet_id: WalletId) -> Result<Vec<GemPrivateKeyAccount>, GemServiceError> {
        Ok(rules::private_key_accounts(&self.wallet(wallet_id).await?))
    }

    pub async fn export_private_key(&self, wallet_id: WalletId, chain: Chain) -> Result<GemWalletSecret, GemServiceError> {
        let wallet = self.wallet(wallet_id).await?;
        if !rules::private_key_chains(&wallet).contains(&chain) {
            return Err(GemServiceError::Core {
                msg: format!("wallet {} has no {chain} private key to export", wallet.id.id()),
            });
        }
        let account = required_account(&wallet, chain)?;
        let password = decode_password(&self.password.get_password(false)?);
        Ok(GemWalletSecret::PrivateKey {
            key: self.keystore.export_private_key(keystore_id_for_wallet(wallet.id.id()), account, password)?,
            scope: rules::private_key_scope(&wallet, chain),
        })
    }

    pub async fn migrate_to_shared_password(&self) -> Result<u32, GemServiceError> {
        let legacy: Vec<(Wallet, String)> = self
            .store
            .get_wallets()
            .await?
            .into_iter()
            .filter(|wallet| wallet.wallet_type != WalletType::View)
            .filter_map(|wallet| match self.password.get_wallet_password(wallet.id.clone()) {
                Ok(Some(password)) => Some(Ok((wallet, password))),
                Ok(None) => None,
                Err(error) => Some(Err(error)),
            })
            .collect::<Result<_, _>>()?;
        if legacy.is_empty() {
            return Ok(0);
        }
        let shared = self.password.get_password(true)?;
        let mut migrated = 0;
        let mut failures = Vec::new();
        for (wallet, password) in legacy {
            match self.migrate_wallet_password(&wallet, &password, &shared) {
                Ok(true) => migrated += 1,
                Ok(false) => {}
                Err(error) => failures.push(format!("keystore {}: {error}", wallet.id.id())),
            }
        }
        if failures.is_empty() {
            return Ok(migrated);
        }
        Err(GemServiceError::Core { msg: failures.join("; ") })
    }

    pub async fn set_pinned(&self, wallet_id: WalletId, pinned: bool) -> Result<(), GemServiceError> {
        self.store.set_pinned(wallet_id, pinned).await
    }

    pub async fn set_avatar_image(&self, wallet_id: WalletId, image: Vec<u8>) -> Result<(), GemServiceError> {
        self.avatar.set_image(wallet_id, image).await
    }

    pub async fn set_avatar_image_url(&self, wallet_id: WalletId, url: String) -> Result<(), GemServiceError> {
        self.avatar.set_image_url(wallet_id, url).await
    }

    pub fn avatar_list(&self, data: Vec<NFTData>) -> GemAvatarList {
        let items = nft_rules::entries(nft_rules::list_items(data, GemNftList::Avatar));
        GemAvatarList {
            phase: GemListPhase::local(!items.is_empty(), screen_empty_state(GemEmptyStateKind::Nfts, false, &[])),
            items,
        }
    }

    pub async fn remove_avatar_image(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        self.avatar.remove_image(wallet_id).await
    }

    pub async fn rename(&self, wallet_id: WalletId, name: String) -> Result<(), GemServiceError> {
        if name.trim().is_empty() {
            return Ok(());
        }
        let wallet = self.wallet(wallet_id.clone()).await?;
        self.store.set_name(wallet_id, name.clone()).await?;
        self.names.save_names(rules::wallet_address_names(&Wallet { name, ..wallet })).await
    }

    pub async fn wallet(&self, wallet_id: WalletId) -> Result<Wallet, GemServiceError> {
        self.store.get_wallet(wallet_id.clone()).await?.ok_or_else(|| GemServiceError::NotFound {
            msg: format!("wallet {} not found", wallet_id.id()),
        })
    }

    pub async fn wallets(&self) -> Result<Vec<Wallet>, GemServiceError> {
        self.store.get_wallets().await
    }
}

impl GemWalletService {
    pub fn preview_import(&self, import: GemWalletImportType) -> Result<GemWalletImport, GemServiceError> {
        match import.validated()? {
            GemWalletImportType::Address { address, chain } => {
                let wallet = rules::view_wallet(String::new(), chain, address);
                Ok(GemWalletImport {
                    wallet_id: wallet.id.id(),
                    wallet_type: WalletType::View,
                    accounts: wallet.accounts.into_iter().map(Into::into).collect(),
                })
            }
            import => Ok(self.keystore.preview_import(keystore_import(import))?),
        }
    }

    async fn store_import(&self, name: String, import: GemWalletImportType, source: WalletSource) -> Result<GemWalletImportResult, GemServiceError> {
        let import = import.validated()?;
        if name.trim().is_empty() {
            return Err(GemServiceError::Core {
                msg: "a wallet cannot be stored without a name".to_string(),
            });
        }
        let preview = self.preview_import(import.clone())?;
        let wallet_id = WalletId::from_id(&preview.wallet_id).ok_or_else(|| GemServiceError::Core {
            msg: format!("invalid wallet id {}", preview.wallet_id),
        })?;
        let wallets = self.store.get_wallets().await?;
        if let Some(wallet) = rules::existing_wallet(&wallets, &wallet_id, preview.wallet_type) {
            if wallet.wallet_type != WalletType::View && !self.keystore.exists(keystore_id_for_wallet(wallet.id.id()))? {
                let password = decode_password(&self.password.get_password(!self.keystore.has_stored_wallets()?)?);
                self.keystore.create_store(keystore_import(import), password)?;
            }
            return Ok(GemWalletImportResult::Existing { wallet });
        }
        let index = rules::next_wallet_index(&wallets);
        let (wallet, stored_secret) = match import {
            GemWalletImportType::Address { address, chain } => (
                Wallet {
                    index,
                    ..rules::view_wallet(name, chain, address)
                },
                None,
            ),
            import => {
                let password = decode_password(&self.password.get_password(!self.keystore.has_stored_wallets()?)?);
                let stored = self.keystore.create_store(keystore_import(import), password)?;
                let wallet = Wallet {
                    id: wallet_id,
                    external_id: None,
                    name,
                    index,
                    wallet_type: stored.wallet_type,
                    accounts: stored.accounts.into_iter().map(rules::account).collect(),
                    is_pinned: false,
                    image_url: None,
                    source,
                };
                (wallet, stored.created.then_some(stored.keystore_id))
            }
        };
        if let Err(error) = self.store_wallet(&wallet).await {
            if let Some(keystore_id) = stored_secret {
                let _ = self.keystore.delete(keystore_id);
            }
            return Err(error);
        }
        if wallet.source == WalletSource::Create {
            self.preferences.complete_initial_synchronization(wallet.id.clone())?;
        }
        self.invalidate_subscriptions()?;
        Ok(GemWalletImportResult::New { wallet })
    }

    pub async fn setup_chains_outcome(&self, chains: Vec<Chain>) -> Result<SetupChainsOutcome, GemServiceError> {
        let candidates: Vec<(Wallet, Vec<Chain>)> = rules::wallets_missing_chains(self.store.get_wallets().await?, &chains)
            .into_iter()
            .filter(|(wallet, _)| self.keystore.exists(keystore_id_for_wallet(wallet.id.id())).unwrap_or(false))
            .take(SETUP_CHAINS_WALLETS_LIMIT)
            .collect();
        if candidates.is_empty() {
            return Ok(SetupChainsOutcome::default());
        }
        let password = decode_password(&self.password.get_password(false)?);
        let mut outcome = SetupChainsOutcome::default();
        let mut subscriptions_changed = false;
        for (mut wallet, missing) in candidates {
            let subscribed = missing.iter().any(Chain::is_indexed);
            match self.add_chains(&mut wallet, missing, password.clone()).await {
                Ok(()) => {
                    subscriptions_changed |= subscribed;
                    outcome.wallets.push(wallet);
                }
                Err(error) => outcome.failures.push((wallet.id, error)),
            }
        }
        if subscriptions_changed {
            self.invalidate_subscriptions()?;
        }
        Ok(outcome)
    }

    async fn add_chains(&self, wallet: &mut Wallet, missing: Vec<Chain>, password: Vec<u8>) -> Result<(), GemServiceError> {
        let accounts = self.keystore.add_accounts(keystore_id_for_wallet(wallet.id.id()), password, missing)?;
        wallet.accounts.extend(accounts.into_iter().map(rules::account));
        self.store_wallet(wallet).await
    }

    async fn remove_hypercore_agents(&self, wallet: &Wallet) -> Result<(), GemServiceError> {
        let agent = Agent::new(Arc::new(SecureStoreWrapper { store: self.secure_preferences.clone() }));
        for address in rules::hypercore_agent_addresses(wallet, &self.store.get_wallets().await?) {
            let _ = agent.remove_credentials(&address);
        }
        Ok(())
    }

    async fn store_wallet(&self, wallet: &Wallet) -> Result<(), GemServiceError> {
        self.store.add_wallet(wallet.clone()).await?;
        self.names.save_names(rules::wallet_address_names(wallet)).await
    }

    fn invalidate_subscriptions(&self) -> Result<(), GemServiceError> {
        self.app_preferences.set_subscriptions_version(self.app_preferences.get_subscriptions_version() + 1)
    }
}

fn keystore_import(import: GemWalletImportType) -> GemImportType {
    match import {
        GemWalletImportType::MulticoinPhrase { words, chains } => GemImportType::MulticoinPhrase { words, chains },
        GemWalletImportType::SinglePhrase { words, chain } => GemImportType::SinglePhrase { words, chain },
        GemWalletImportType::PrivateKey { value, chain } => GemImportType::PrivateKey { value, chain },
        GemWalletImportType::Address { address, chain } => GemImportType::PrivateKey { value: address, chain },
    }
}

#[cfg(test)]
mod tests {
    use primitives::Account;

    #[test]
    fn test_wallet_details_carry_the_explorer_for_a_single_account() {
        let testkit = WalletTestkit::new();
        let wallet = Wallet::mock_with_accounts(Account::mock_chains(&[Chain::Ethereum], "0xabc"));

        let details = testkit.service.wallet_details(wallet);

        assert_eq!(details.address.as_ref().map(|address| address.address.as_str()), Some("0xabc"));
        assert!(
            details.address.as_ref().is_some_and(|address| address.menu.iter().any(|item| matches!(item, crate::models::list::GemRowMenuItem::Open { .. }))),
            "the screen does not ask a second service for the link"
        );

        let multiple = Wallet::mock_with_accounts(Account::mock_chains(&[Chain::Ethereum, Chain::Bitcoin], "0xabc"));
        let details = testkit.service.wallet_details(multiple);

        assert!(details.address.is_none(), "no single address means no link");
    }

    #[test]
    fn test_an_avatar_picker_without_nfts_shows_the_nft_empty_state() {
        let testkit = WalletTestkit::new();

        assert_eq!(testkit.service.avatar_list(vec![NFTData::mock()]).phase, GemListPhase::Rows);
        assert_eq!(
            testkit.service.avatar_list(vec![]).phase,
            GemListPhase::Empty {
                state: screen_empty_state(GemEmptyStateKind::Nfts, false, &[])
            }
        );
    }
    use std::fs;

    use futures::executor::block_on;
    use primitives::{AddressType, Currency};

    use super::testkit::{OTHER_PHRASE, PHRASE, TEST_PASSWORD, WalletTestkit};
    use super::*;

    #[test]
    fn test_delete_wallet_removes_secret_copies_preserves_preferences_and_reports_outcome() {
        block_on(async {
            let context = WalletTestkit::new();
            let kept = context.import("Kept", OTHER_PHRASE).await;
            let deleted = context.import("Deleted", PHRASE).await;
            let legacy_path = context.directory.path().join(rules::legacy_keystore_id(&deleted));
            fs::write(&legacy_path, "{}").unwrap();
            context.service.session.set_current_wallet_id(Some(deleted.id.clone())).unwrap();

            let outcome = context.service.delete_wallet(deleted.id.clone()).await.unwrap();

            assert_eq!(outcome, GemWalletDeletion::WalletsRemaining);
            assert!(!context.keystore_path(&deleted).exists());
            assert!(!legacy_path.exists());
            assert!(context.keystore_path(&kept).exists());
            assert_eq!(context.service.session.get_current_wallet_id().unwrap(), Some(kept.id.clone()));

            context.service.app_preferences.set_currency(Currency::EUR).unwrap();

            let outcome = context.service.delete_wallet(kept.id.clone()).await.unwrap();

            assert_eq!(outcome, GemWalletDeletion::LastWalletDeleted);
            assert!(!context.keystore_path(&kept).exists());
            assert_eq!(context.service.session.get_current_wallet_id().unwrap(), None);
            assert_eq!(context.service.app_preferences.get_currency(), Currency::EUR);
        });
    }

    #[test]
    fn test_delete_wallet_removes_its_hyperliquid_agent_key_and_keeps_another_wallets() {
        block_on(async {
            let context = WalletTestkit::new();
            let kept = context.import_chains("Kept", OTHER_PHRASE, vec![Chain::HyperCore]).await;
            let deleted = context.import_chains("Deleted", PHRASE, vec![Chain::HyperCore]).await;
            let agent = Agent::new(Arc::new(SecureStoreWrapper { store: context.secure_store.clone() }));
            agent.get_or_create_credentials(&kept.accounts[0].address).unwrap();
            let kept_values = context.secure_store.values.lock().unwrap().clone();
            agent.get_or_create_credentials(&deleted.accounts[0].address).unwrap();

            context.service.delete_wallet(deleted.id.clone()).await.unwrap();

            assert_eq!(*context.secure_store.values.lock().unwrap(), kept_values);
            assert_eq!(kept_values.len(), 2);
        });
    }

    #[test]
    fn test_delete_wallet_removes_the_wallet_and_its_secret_when_the_agent_key_cannot_be_removed() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import_chains("Deleted", PHRASE, vec![Chain::HyperCore]).await;
            *context.secure_store.remove_error.lock().unwrap() = Some(GemServiceError::Platform { msg: "locked".to_string() });

            let outcome = context.service.delete_wallet(wallet.id.clone()).await.unwrap();

            assert_eq!(outcome, GemWalletDeletion::LastWalletDeleted);
            assert!(!context.keystore_path(&wallet).exists());
            assert_eq!(context.service.wallets().await.unwrap().len(), 0);
        });
    }

    #[test]
    fn test_wallet_accounts_are_named_after_the_wallet_until_it_is_deleted() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Savings", PHRASE).await;
            let account = wallet.accounts[0].clone();
            let name = async |context: &WalletTestkit| context.service.names.address_name(account.chain, account.address.clone()).await.unwrap();

            let stored = name(&context).await.unwrap();
            assert_eq!((stored.name.as_str(), stored.address_type), ("Savings", AddressType::InternalWallet));

            context.service.rename(wallet.id.clone(), "Spending".to_string()).await.unwrap();
            assert_eq!(name(&context).await.unwrap().name, "Spending");

            context.service.rename(wallet.id.clone(), " ".to_string()).await.unwrap();
            assert_eq!(name(&context).await.unwrap().name, "Spending");

            context.service.delete_wallet(wallet.id.clone()).await.unwrap();
            assert!(name(&context).await.is_none());
        });
    }

    #[test]
    fn test_import_activates_a_new_wallet_but_not_an_existing_one() {
        block_on(async {
            let context = WalletTestkit::new();
            let request = |words: [&str; 12], default_name: &str| GemWalletImportRequest {
                kind: GemWalletImportKind::Phrase,
                chain: Some(Chain::Ethereum),
                input: words.join(" "),
                name_record: None,
                default_name: default_name.to_string(),
                source: WalletSource::Import,
            };

            let first = context.service.import_wallet(request(PHRASE, "Wallet #1")).await.unwrap();

            assert!(matches!(first, GemWalletImportResult::New { .. }));
            assert_eq!(first.wallet().name, "Wallet #1");
            assert_eq!(context.service.current_wallet_id().unwrap(), Some(first.wallet().id), "the import activates the wallet without a second call");

            let second = context.service.import_wallet(request(OTHER_PHRASE, "Wallet #2")).await.unwrap();

            assert!(matches!(second, GemWalletImportResult::New { .. }));
            assert_eq!(context.service.current_wallet_id().unwrap(), Some(second.wallet().id));

            let again = context.service.import_wallet(request(PHRASE, "Wallet #3")).await.unwrap();

            assert!(matches!(again, GemWalletImportResult::Existing { .. }));
            assert_eq!(again.wallet().id, first.wallet().id);
            assert_eq!(context.service.current_wallet_id().unwrap(), Some(second.wallet().id), "an existing wallet opens only when the user continues from the sheet");

            let error = context.service.import_wallet(request(PHRASE, "   ")).await.unwrap_err();

            assert!(matches!(error, GemServiceError::Core { .. }), "a wallet is never stored under a blank name");
        });
    }

    #[test]
    fn test_import_creates_the_keystore_password_only_while_the_keystore_is_empty() {
        block_on(async {
            let context = WalletTestkit::new();
            context.import("First", PHRASE).await;
            context.import("Second", OTHER_PHRASE).await;

            assert_eq!(*context.passwords.create_requests.lock().unwrap(), vec![true, false]);
        });
    }

    #[test]
    fn test_importing_the_phrase_again_rebuilds_a_missing_secret() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Wallet", PHRASE).await;
            fs::remove_file(context.keystore_path(&wallet)).unwrap();
            let import = GemWalletImportType::MulticoinPhrase {
                words: PHRASE.iter().map(ToString::to_string).collect(),
                chains: vec![Chain::Ethereum],
            };

            let result = context.service.store_import("Again".to_string(), import, WalletSource::Import).await.unwrap();

            match result {
                GemWalletImportResult::Existing { wallet: existing } => assert_eq!(existing.id, wallet.id),
                GemWalletImportResult::New { .. } => panic!("the wallet already existed"),
            }
            assert!(context.keystore_path(&wallet).exists());
            match context.service.export_secret(wallet.id).await.unwrap() {
                GemWalletSecret::Words { words } => assert_eq!(words.join(" "), PHRASE.join(" ")),
                GemWalletSecret::PrivateKey { .. } => panic!("a phrase wallet exports words"),
            }
        });
    }

    #[test]
    fn test_an_unreadable_secret_is_never_rebuilt_or_removed() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Wallet", PHRASE).await;
            let path = context.keystore_path(&wallet);
            let unreadable = "not a keystore";
            fs::write(&path, unreadable).unwrap();
            let import = GemWalletImportType::MulticoinPhrase {
                words: PHRASE.iter().map(ToString::to_string).collect(),
                chains: vec![Chain::Ethereum],
            };

            assert!(
                context.service.store_import("Again".to_string(), import, WalletSource::Import).await.is_err(),
                "an unreadable file is a read error, not a missing secret"
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), unreadable, "the file is not rebuilt or removed");
        });
    }

    #[test]
    fn test_a_failed_wallet_write_keeps_a_secret_the_import_reused() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Wallet", PHRASE).await;
            context.wallets.wallets.lock().unwrap().clear();
            *context.wallets.add_wallet_error.lock().unwrap() = Some(GemServiceError::Store { msg: "disk full".to_string() });
            let import = GemWalletImportType::MulticoinPhrase {
                words: PHRASE.iter().map(ToString::to_string).collect(),
                chains: vec![Chain::Ethereum],
            };

            assert!(context.service.store_import("Again".to_string(), import, WalletSource::Import).await.is_err());

            assert!(context.keystore_path(&wallet).exists(), "the rollback deletes only a file this import wrote");
        });
    }

    #[test]
    fn test_a_failed_wallet_write_removes_the_secret_it_stored() {
        block_on(async {
            let context = WalletTestkit::new();
            let import = GemWalletImportType::MulticoinPhrase {
                words: PHRASE.iter().map(ToString::to_string).collect(),
                chains: vec![Chain::Ethereum],
            };
            *context.wallets.add_wallet_error.lock().unwrap() = Some(GemServiceError::Store { msg: "disk full".to_string() });

            let error = context.service.store_import("First".to_string(), import.clone(), WalletSource::Create).await.unwrap_err();

            assert!(matches!(error, GemServiceError::Store { .. }));
            assert!(!context.service.keystore.has_stored_wallets().unwrap());
            assert!(context.wallets.get_wallets().await.unwrap().is_empty());

            *context.wallets.add_wallet_error.lock().unwrap() = None;
            let result = context.service.store_import("First".to_string(), import, WalletSource::Create).await.unwrap();
            assert!(matches!(result, GemWalletImportResult::New { .. }));
        });
    }

    #[test]
    fn test_export_secret_follows_the_wallet_type() {
        block_on(async {
            let context = WalletTestkit::new();
            let phrase = context.import("Phrase", PHRASE).await;
            let key = "0x4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318".to_string();
            let import = GemWalletImportType::PrivateKey { value: key.clone(), chain: Chain::Ethereum };
            let GemWalletImportResult::New { wallet: private, .. } = context.service.store_import("Key".to_string(), import, WalletSource::Import).await.unwrap() else {
                panic!("expected a new wallet");
            };
            let view = rules::view_wallet("View".to_string(), Chain::Ethereum, private.accounts[0].address.clone());
            context.service.store.add_wallet(view.clone()).await.unwrap();

            assert_eq!(
                context.service.export_secret(phrase.id.clone()).await.unwrap(),
                GemWalletSecret::Words {
                    words: PHRASE.iter().map(ToString::to_string).collect()
                }
            );
            assert_eq!(
                context.service.export_secret(private.id.clone()).await.unwrap(),
                GemWalletSecret::PrivateKey {
                    key,
                    scope: model::GemPrivateKeyScope::OneChain
                }
            );
            assert!(context.service.export_secret(view.id.clone()).await.is_err());
        });
    }

    #[test]
    fn test_export_private_key_matches_the_phrase_account() {
        block_on(async {
            let context = WalletTestkit::new();
            let phrase = context.import("Phrase", PHRASE).await;
            let GemWalletSecret::PrivateKey { key, .. } = context.service.export_private_key(phrase.id.clone(), Chain::Ethereum).await.unwrap() else {
                panic!("expected a private key");
            };

            let import = GemWalletImportType::PrivateKey { value: key.clone(), chain: Chain::Ethereum };
            let GemWalletImportResult::New { wallet: private, .. } = context.service.store_import("Key".to_string(), import, WalletSource::Import).await.unwrap() else {
                panic!("expected a new wallet");
            };
            assert_eq!(private.accounts[0].address, phrase.account(Chain::Ethereum).unwrap().address);
            assert_eq!(
                context.service.export_private_key(private.id.clone(), Chain::Ethereum).await.unwrap(),
                GemWalletSecret::PrivateKey {
                    key,
                    scope: model::GemPrivateKeyScope::OneChain
                }
            );
            assert!(context.service.export_private_key(phrase.id.clone(), Chain::Bitcoin).await.is_err());
            assert!(context.service.export_private_key(private.id.clone(), Chain::Solana).await.is_err());
        });
    }

    #[test]
    fn test_setup_chains_reads_the_password_only_when_a_wallet_can_gain_a_chain() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Only", PHRASE).await;
            let reads = || context.passwords.create_requests.lock().unwrap().len();
            let before = reads();

            context.service.setup_chains_outcome(vec![Chain::Ethereum]).await.unwrap();

            assert_eq!(reads(), before, "a wallet that misses no chain never unlocks the keystore");

            let _ = context.service.keystore.delete(keystore_id_for_wallet(wallet.id.id()));
            context.service.setup_chains_outcome(vec![Chain::Ethereum, Chain::Solana]).await.unwrap();

            assert_eq!(reads(), before, "a wallet with no keystore is skipped before the password is read");
            assert_eq!(context.service.wallets().await.unwrap()[0].accounts.len(), 1);
        });
    }

    #[test]
    fn test_setup_chains_keeps_going_when_one_keystore_cannot_be_read() {
        block_on(async {
            let context = WalletTestkit::new();
            let broken = context.import("Broken", PHRASE).await;
            let healthy = context.import("Healthy", OTHER_PHRASE).await;
            context.lock_out(&broken);

            let outcome = context.service.setup_chains_outcome(vec![Chain::Ethereum, Chain::Solana]).await.unwrap();

            assert_eq!(outcome.failures.len(), 1);
            assert_eq!(outcome.failures[0].0, broken.id);
            assert_eq!(outcome.wallets.len(), 1, "the healthy wallet must still be set up");
            assert_eq!(outcome.wallets[0].id, healthy.id);
            let stored = context.service.wallets().await.unwrap();
            let stored_healthy = stored.iter().find(|wallet| wallet.id == healthy.id).unwrap();
            assert!(stored_healthy.accounts.iter().any(|account| account.chain == Chain::Solana));
        });
    }

    #[test]
    fn test_every_wallet_change_bumps_the_subscriptions_version() {
        block_on(async {
            let context = WalletTestkit::new();
            context.service.app_preferences.set_subscriptions_version(4).unwrap();

            let wallet = context.import("Imported", PHRASE).await;
            assert_eq!(context.service.app_preferences.get_subscriptions_version(), 5, "import must bump");

            context.service.setup_chains_outcome(vec![Chain::Ethereum, Chain::Solana]).await.unwrap();
            assert_eq!(context.service.app_preferences.get_subscriptions_version(), 6, "adding a chain must bump");

            let before = context.service.app_preferences.get_subscriptions_version();
            context.service.setup_chains_outcome(vec![Chain::Ethereum, Chain::Solana]).await.unwrap();
            assert_eq!(context.service.app_preferences.get_subscriptions_version(), before, "a setup that adds no chain must not bump");

            let before = context.service.app_preferences.get_subscriptions_version();
            context.service.setup_chains_outcome(vec![Chain::Ethereum, Chain::Solana, Chain::Lightning]).await.unwrap();
            assert_eq!(context.service.app_preferences.get_subscriptions_version(), before, "adding only unsubscribed chains must not bump");
            assert!(context.service.wallets().await.unwrap()[0].account(Chain::Lightning).is_some());

            let second = context.import("Second", OTHER_PHRASE).await;
            let before = context.service.app_preferences.get_subscriptions_version();
            context.service.delete_wallet(second.id.clone()).await.unwrap();
            assert_eq!(context.service.app_preferences.get_subscriptions_version(), before + 1, "deleting one of several wallets must bump");

            let before = context.service.app_preferences.get_subscriptions_version();
            context.service.delete_wallet(wallet.id.clone()).await.unwrap();
            assert_eq!(context.service.app_preferences.get_subscriptions_version(), before + 1, "deleting the last wallet must bump without resetting app preferences");
        });
    }

    #[test]
    fn test_migration_rekeys_a_legacy_wallet_and_can_be_run_again() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Legacy", PHRASE).await;
            let keystore_id = keystore_id_for_wallet(wallet.id.id());
            let legacy = "0f0e0d0c0b0a09080706050403020100f0e0d0c0b0a090807060504030201000";
            context.service.keystore.change_password(keystore_id.clone(), decode_password(TEST_PASSWORD), decode_password(legacy)).unwrap();
            context.passwords.wallet_passwords.lock().unwrap().insert(wallet.id.id(), legacy.to_string());

            assert_eq!(context.service.migrate_to_shared_password().await.unwrap(), 1);
            assert!(context.service.keystore.opens_with(keystore_id.clone(), decode_password(TEST_PASSWORD)));
            assert!(context.passwords.wallet_passwords.lock().unwrap().is_empty());

            assert_eq!(context.service.migrate_to_shared_password().await.unwrap(), 0);
            assert!(context.service.keystore.opens_with(keystore_id, decode_password(TEST_PASSWORD)));
        });
    }

    #[test]
    fn test_migration_drops_an_alias_that_already_holds_the_shared_password() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Aliased", PHRASE).await;
            context.passwords.wallet_passwords.lock().unwrap().insert(wallet.id.id(), TEST_PASSWORD.to_string());

            assert_eq!(context.service.migrate_to_shared_password().await.unwrap(), 0);
            assert!(context.passwords.wallet_passwords.lock().unwrap().is_empty());
            assert!(context.service.keystore.opens_with(keystore_id_for_wallet(wallet.id.id()), decode_password(TEST_PASSWORD)));
        });
    }

    #[test]
    fn test_migration_keeps_the_legacy_password_when_rekeying_fails() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Unmigratable", PHRASE).await;
            let keystore_id = keystore_id_for_wallet(wallet.id.id());
            let actual = "0f0e0d0c0b0a09080706050403020100f0e0d0c0b0a090807060504030201000";
            let wrong = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
            context.service.keystore.change_password(keystore_id.clone(), decode_password(TEST_PASSWORD), decode_password(actual)).unwrap();
            context.passwords.wallet_passwords.lock().unwrap().insert(wallet.id.id(), wrong.to_string());
            let other = context.import("Migratable", OTHER_PHRASE).await;
            let other_keystore_id = keystore_id_for_wallet(other.id.id());
            context.service.keystore.change_password(other_keystore_id.clone(), decode_password(TEST_PASSWORD), decode_password(actual)).unwrap();
            context.passwords.wallet_passwords.lock().unwrap().insert(other.id.id(), actual.to_string());

            assert!(context.service.migrate_to_shared_password().await.is_err());
            assert_eq!(context.passwords.wallet_passwords.lock().unwrap().get(&wallet.id.id()).map(String::as_str), Some(wrong));
            assert!(context.service.keystore.opens_with(keystore_id, decode_password(actual)));
            assert!(
                context.service.keystore.opens_with(other_keystore_id, decode_password(TEST_PASSWORD)),
                "one wallet that cannot be re-keyed does not stop the others from migrating"
            );
            assert_eq!(context.passwords.wallet_passwords.lock().unwrap().get(&other.id.id()), None);
        });
    }

    #[test]
    fn test_migration_keeps_the_password_of_a_wallet_with_no_v4_keystore() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("PendingV3", PHRASE).await;
            let keystore_id = keystore_id_for_wallet(wallet.id.id());
            let legacy = "0f0e0d0c0b0a09080706050403020100f0e0d0c0b0a090807060504030201000";
            context.passwords.wallet_passwords.lock().unwrap().insert(wallet.id.id(), legacy.to_string());
            context.service.keystore.delete(keystore_id.clone()).unwrap();

            assert_eq!(context.service.migrate_to_shared_password().await.unwrap(), 0);
            assert_eq!(context.passwords.wallet_passwords.lock().unwrap().get(&wallet.id.id()).map(String::as_str), Some(legacy));
        });
    }

    #[test]
    fn test_migration_clears_a_legacy_entry_left_by_an_interrupted_run() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Interrupted", PHRASE).await;
            let stale = "0f0e0d0c0b0a09080706050403020100f0e0d0c0b0a090807060504030201000";
            context.passwords.wallet_passwords.lock().unwrap().insert(wallet.id.id(), stale.to_string());

            assert_eq!(context.service.migrate_to_shared_password().await.unwrap(), 0);
            assert!(context.passwords.wallet_passwords.lock().unwrap().is_empty());
            assert!(context.service.keystore.opens_with(keystore_id_for_wallet(wallet.id.id()), decode_password(TEST_PASSWORD)));
        });
    }

    #[test]
    fn test_delete_wallet_keeps_the_record_when_a_secret_copy_survives() {
        block_on(async {
            let context = WalletTestkit::new();
            let wallet = context.import("Blocked", PHRASE).await;
            fs::remove_file(context.keystore_path(&wallet)).unwrap();
            fs::create_dir(context.keystore_path(&wallet)).unwrap();

            let error = context.service.delete_wallet(wallet.id.clone()).await.unwrap_err();

            assert!(matches!(error, GemServiceError::Core { .. }), "{error:?}");
            assert_eq!(context.service.wallets().await.unwrap().len(), 1);
        });
    }
}
