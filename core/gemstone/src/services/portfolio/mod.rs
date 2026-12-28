pub mod model;
pub mod rules;
pub mod session;
pub mod store;

use std::sync::Arc;

use primitives::{Chain, ChartPeriod, PortfolioAsset, PortfolioAssetsRequest, PortfolioData, PortfolioType, Wallet, WalletId, WalletType};

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::models::state::GemLoadState;
use crate::services::error::GemServiceError;
use crate::services::perpetual::GemPerpetualService;
use crate::services::preferences::GemPreferencesService;
use crate::services::price::GemPriceService;

pub use model::{GemPortfolioAsset, GemPortfolioValues};
pub use session::{GemPortfolioRequest, GemPortfolioResult, GemPortfolioSession, GemPortfolioViewState};
pub use store::GemPortfolioStore;

#[derive(uniffi::Object)]
pub struct GemPortfolioService {
    api: Arc<GemDeviceApiClient>,
    store: Arc<dyn GemPortfolioStore>,
    price: Arc<GemPriceService>,
    perpetual: Arc<GemPerpetualService>,
    preferences: Arc<GemPreferencesService>,
}

#[uniffi::export]
impl GemPortfolioService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemDeviceApiClient>, store: Arc<dyn GemPortfolioStore>, price: Arc<GemPriceService>, perpetual: Arc<GemPerpetualService>, preferences: Arc<GemPreferencesService>) -> Self {
        Self { api, store, price, perpetual, preferences }
    }

    pub fn show_perpetuals(&self, wallet_type: WalletType, chains: Vec<Chain>) -> bool {
        self.preferences.show_perpetuals(wallet_type, chains)
    }

    pub async fn refresh(&self, wallet: Wallet, request: GemPortfolioRequest) -> GemPortfolioResult {
        let (data, assets) = match request.portfolio_type {
            PortfolioType::Wallet => self.wallet_portfolio(wallet.id, &request).await,
            PortfolioType::Perpetuals => (self.perpetual_portfolio(wallet, request.period).await, vec![]),
        };
        GemPortfolioResult {
            request,
            state: GemLoadState::of(&data),
            data: data.ok(),
            assets,
        }
    }
}

impl GemPortfolioService {
    async fn wallet_portfolio(&self, wallet_id: WalletId, request: &GemPortfolioRequest) -> (Result<PortfolioData, GemServiceError>, Vec<GemPortfolioAsset>) {
        let assets = match self.store.get_portfolio_assets(wallet_id.clone()).await {
            Ok(assets) => assets,
            Err(error) => return (Err(error), vec![]),
        };
        let selected = assets.iter().filter(|data| request.asset_id.as_ref().is_none_or(|asset_id| *asset_id == data.asset.id)).map(rules::portfolio_asset).collect();
        let values = self.wallet_values(wallet_id, selected, request.period).await;
        (values.map(rules::wallet_portfolio_data), rules::portfolio_asset_rows(&assets, &request.currency))
    }

    async fn perpetual_portfolio(&self, wallet: Wallet, period: ChartPeriod) -> Result<PortfolioData, GemServiceError> {
        Ok(rules::perpetual_portfolio_data(self.perpetual.get_portfolio(wallet).await?, period))
    }

    async fn wallet_values(&self, wallet_id: WalletId, assets: Vec<PortfolioAsset>, period: ChartPeriod) -> Result<GemPortfolioValues, GemServiceError> {
        let portfolio = self.api.client.get_portfolio(wallet_id.id(), period, PortfolioAssetsRequest { assets }).await.map_err(GemApiError::from)?;
        let currency = self.preferences.get_currency();
        let rate = self.price.rate(currency.clone()).await?.ok_or_else(|| GemServiceError::InvalidInput {
            msg: format!("unknown currency: {currency}"),
        })?;
        Ok(rules::converted_portfolio(portfolio, rate.rate))
    }
}
