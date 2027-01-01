use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use primitives::{Asset, AssetBasic, AssetProperties, AssetScore, FiatQuote, FiatQuoteType, FiatTransactionData, WalletId};

use super::{GemFiatQuoteRequest, GemFiatQuoteService, GemFiatQuotesResult, GemFiatService, GemFiatSession, GemFiatStore};
use crate::api::{GemApiClient, GemDeviceApiClient};
use crate::gateway::GemGateway;
use crate::services::amount::model::GemNumberFormat;
use crate::services::assets::GemAssetsService;
use crate::services::assets::testkit::MemoryAssetStore;
use crate::services::auth::GemAuthService;
use crate::services::balance::GemBalanceService;
use crate::services::balance::testkit::MemoryBalanceStore;
use crate::services::config::GemConfigService;
use crate::services::error::GemServiceError;
use crate::services::node::GemNodeService;
use crate::services::preferences::{GemPreferencesService, testkit::MemoryPreferencesStore};
use crate::services::price::{GemPriceService, testkit::MemoryPriceStore};
use crate::services::stream::testkit::SubscriptionTestkit;
use crate::services::transfer::GemRecentActivityService;
use crate::services::transfer::testkit::MemoryRecentActivityStore;
use crate::services::wallet::testkit::{PHRASE, WalletTestkit};
use crate::services::wallet_session::GemWalletSessionService;
use crate::testkit::{EmptyPreferences, TestAlienProvider};

impl GemFiatSession {
    pub fn mock(quote_type: FiatQuoteType, amount: Option<u32>) -> Self {
        Self::new(quote_type, amount, GemNumberFormat { decimal_separator: ".".to_string() }, |_| None)
    }
}

impl GemFiatQuotesResult {
    pub fn mock(quotes: Vec<FiatQuote>) -> Self {
        Self {
            request: GemFiatQuoteRequest {
                quote_type: FiatQuoteType::Buy,
                amount: 50.0,
            },
            quotes,
            error: None,
        }
    }
}

#[derive(Default)]
pub struct MemoryFiatStore {
    pub transaction_writes: Mutex<Vec<(WalletId, Vec<FiatTransactionData>)>>,
}

#[async_trait]
impl GemFiatStore for MemoryFiatStore {
    async fn set_transactions(&self, wallet_id: WalletId, transactions: Vec<FiatTransactionData>) -> Result<(), GemServiceError> {
        self.transaction_writes.lock().unwrap().push((wallet_id, transactions));
        Ok(())
    }
}

pub struct FiatQuoteTestkit {
    pub service: GemFiatQuoteService,
    pub balances: Arc<MemoryBalanceStore>,
    pub recents: Arc<MemoryRecentActivityStore>,
    pub wallets: WalletTestkit,
    pub provider: Arc<TestAlienProvider>,
}

impl FiatQuoteTestkit {
    pub async fn new(asset: &Asset) -> Self {
        let wallets = WalletTestkit::new();
        let wallet = wallets.import("Fiat", PHRASE).await;
        let preferences_store = Arc::new(MemoryPreferencesStore::default());
        let preferences = Arc::new(GemPreferencesService::new(preferences_store.clone()));
        let session = Arc::new(GemWalletSessionService::mock(wallets.wallets.clone(), Some(wallet.id)));
        let provider = Arc::new(TestAlienProvider::with_json(200, r#"{"redirectUrl":"https://provider.example/checkout"}"#));
        let api = Arc::new(GemDeviceApiClient::mock(provider.clone()));
        let auth = Arc::new(GemAuthService::mock(api.clone(), &wallets));
        let asset_store = Arc::new(MemoryAssetStore {
            assets: Mutex::new(vec![AssetBasic::new(asset.clone(), AssetProperties::default(asset.id.clone()), AssetScore::default())]),
            ..Default::default()
        });
        let gateway = Arc::new(GemGateway::new(provider.clone(), Arc::new(GemNodeService::mock()), preferences_store, Arc::new(EmptyPreferences), asset_store.clone()));
        let assets = Arc::new(GemAssetsService::new(
            Arc::new(GemApiClient::new(provider.clone())),
            gateway.clone(),
            asset_store,
            Arc::new(GemPriceService::mock(Arc::new(MemoryPriceStore::default()))),
            preferences,
        ));
        let balances = Arc::new(MemoryBalanceStore::default());
        let recents = Arc::new(MemoryRecentActivityStore::default());
        let balance = Arc::new(GemBalanceService::new(gateway, balances.clone(), assets.clone(), session.clone(), Arc::new(SubscriptionTestkit::new(&[], &[]).service)));
        let fiat = Arc::new(GemFiatService::new(api, assets, Arc::new(MemoryFiatStore::default())));
        Self {
            service: GemFiatQuoteService::new(
                fiat,
                balance,
                session.clone(),
                Arc::new(GemRecentActivityService::new(recents.clone(), session)),
                Arc::new(GemConfigService::mock(provider.clone())),
                auth,
            ),
            balances,
            recents,
            wallets,
            provider,
        }
    }
}
