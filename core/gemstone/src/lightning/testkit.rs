use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use primitives::{Asset, Chain, Wallet};

use super::GemLightningService;
use crate::services::asset_discovery::testkit::DiscoveryTestkit;
use crate::services::assets::rules::default_asset_basic;
use crate::services::error::GemServiceError;
use crate::services::preferences::GemSecureStore;
use crate::services::wallet::testkit::{PHRASE, WalletTestkit};
use crate::testkit::TestAlienProvider;

#[derive(Default)]
pub struct UnreadableSecureStore {
    pub keys: Mutex<Vec<String>>,
}

impl GemSecureStore for UnreadableSecureStore {
    fn get(&self, key: String) -> Result<Option<String>, GemServiceError> {
        Ok(self.keys.lock().unwrap().contains(&key).then(|| "unreadable".to_string()))
    }

    fn set(&self, key: String, _value: String) -> Result<(), GemServiceError> {
        self.keys.lock().unwrap().push(key);
        Ok(())
    }

    fn remove(&self, key: String) -> Result<(), GemServiceError> {
        self.keys.lock().unwrap().retain(|stored| *stored != key);
        Ok(())
    }
}

impl GemLightningService {
    pub fn mock(wallets: &WalletTestkit, secure: Arc<dyn GemSecureStore>, discovery: &DiscoveryTestkit) -> Self {
        Self::new(
            discovery.provider.clone(),
            wallets.keystore.clone(),
            wallets.passwords.clone(),
            secure,
            discovery.wallet_preferences.clone(),
            discovery.balance.clone(),
            discovery.transactions.clone(),
            discovery.session.clone(),
        )
    }
}

pub struct LightningTestkit {
    pub service: GemLightningService,
    pub wallet: Wallet,
    pub wallets: WalletTestkit,
    pub secure: Arc<UnreadableSecureStore>,
    pub discovery: DiscoveryTestkit,
}

impl LightningTestkit {
    pub fn new() -> Self {
        let wallets = WalletTestkit::new();
        let wallet = block_on(wallets.import_chains("Wallet", PHRASE, vec![Chain::Ethereum, Chain::Lightning]));
        let provider = Arc::new(TestAlienProvider::with_status(200));
        let discovery = DiscoveryTestkit::with_provider(provider, wallet.clone());
        discovery.asset_store.assets.lock().unwrap().push(default_asset_basic(Asset::from_chain(Chain::Lightning)));
        let secure = Arc::new(UnreadableSecureStore::default());
        let service = GemLightningService::mock(&wallets, secure.clone(), &discovery);
        Self { service, wallet, wallets, secure, discovery }
    }
}
