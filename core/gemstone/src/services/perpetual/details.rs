use std::sync::Arc;

use primitives::{Asset, AssetId, Chain, ChartPeriod, Perpetual, PerpetualPosition, WalletId};

use super::candles::{GemCandleRequest, GemCandleResult};
use super::model::{GemPerpetualDetails, GemPerpetualPositionKind, GemPerpetualRefreshFailure, GemPerpetualRefreshStep};
use super::{GemPerpetualService, rules};
use crate::models::list::GemInfoTopic;
use crate::models::perpetual::GemPerpetualSubscription;
use crate::models::state::GemLoadState;
use crate::services::amount::model::{GemAmountRequest, GemLeverageSelection, GemNumberFormat, GemPerpetualAmountSession};
use crate::services::assets::GemAssetsService;
use crate::services::error::GemServiceError;
use crate::services::failures::record_result;
use crate::services::preferences::GemPreferencesService;
use crate::services::transactions::GemTransactionsService;
use crate::services::transfer::GemTransferData;
use crate::services::wallet_session::GemWalletSessionService;

#[derive(uniffi::Object)]
pub struct GemPerpetualDetailsService {
    perpetuals: Arc<GemPerpetualService>,
    transactions: Arc<GemTransactionsService>,
    assets: Arc<GemAssetsService>,
    preferences: Arc<GemPreferencesService>,
    session: Arc<GemWalletSessionService>,
}

#[uniffi::export]
impl GemPerpetualDetailsService {
    #[uniffi::constructor]
    pub fn new(perpetuals: Arc<GemPerpetualService>, transactions: Arc<GemTransactionsService>, assets: Arc<GemAssetsService>, preferences: Arc<GemPreferencesService>, session: Arc<GemWalletSessionService>) -> Self {
        Self {
            perpetuals,
            transactions,
            assets,
            preferences,
            session,
        }
    }

    pub fn unavailable_topic(&self) -> Option<GemInfoTopic> {
        self.perpetuals.unavailable_topic()
    }

    pub fn details(&self, wallet_id: WalletId, perpetual: Perpetual, asset: Asset, positions: Vec<PerpetualPosition>, associated_assets: Vec<Asset>) -> GemPerpetualDetails {
        rules::details(&perpetual, &asset, positions, associated_assets, self.perpetuals.allows_actions(wallet_id))
    }

    pub fn position_request(&self, perpetual: Perpetual, asset: Asset, position: Option<PerpetualPosition>, kind: GemPerpetualPositionKind, format: GemNumberFormat) -> Result<GemAmountRequest, GemServiceError> {
        let action = rules::position_action(&perpetual, &asset, position, kind, self.preferences.get_perpetual_margin_type())?;
        Ok(GemAmountRequest::Perpetual {
            session: GemPerpetualAmountSession::new(
                action,
                self.preferences.get_perpetual_leverage(),
                self.preferences.get_perpetual_take_profit_percent(),
                self.preferences.get_perpetual_stop_loss_percent(),
                format,
            ),
        })
    }

    pub fn close_transfer(&self, perpetual: Perpetual, asset: Asset, position: Option<PerpetualPosition>) -> Result<GemTransferData, GemServiceError> {
        rules::close_transfer(&perpetual, &asset, position)
    }

    pub fn leverage_selection(&self, perpetual: Perpetual, position: Option<PerpetualPosition>) -> Result<GemLeverageSelection, GemServiceError> {
        rules::leverage_selection(&perpetual, position)
    }

    pub fn leverage_transfer(&self, perpetual: Perpetual, asset: Asset, position: Option<PerpetualPosition>, leverage: u8) -> Result<Option<GemTransferData>, GemServiceError> {
        rules::leverage_transfer(&perpetual, &asset, position, leverage)
    }

    pub fn chart_period(&self) -> ChartPeriod {
        self.preferences.get_perpetual_chart_period()
    }

    pub fn candle_subscription(&self, perpetual: Perpetual, period: ChartPeriod) -> GemPerpetualSubscription {
        GemPerpetualSubscription::Candle {
            symbol: rules::symbol(&perpetual),
            interval: rules::candle_interval(&period).to_string(),
        }
    }

    pub fn market_subscription(&self, perpetual: Perpetual) -> GemPerpetualSubscription {
        GemPerpetualSubscription::MarketData { symbol: rules::symbol(&perpetual) }
    }

    pub async fn candles(&self, request: GemCandleRequest) -> GemCandleResult {
        self.remember_period(request.period);
        let candles = self.perpetuals.get_candlesticks(Chain::HyperCore, request.symbol.clone(), request.period).await;
        GemCandleResult {
            request,
            state: GemLoadState::of(&candles),
            candles: candles.unwrap_or_default(),
        }
    }

    pub async fn refresh(&self, asset_id: AssetId) -> Vec<GemPerpetualRefreshFailure> {
        let mut failures = Vec::new();
        let (positions, transactions, asset) = futures::join!(self.sync_positions(), self.sync_transactions(asset_id.clone()), self.assets.update_asset(asset_id));
        record_result(&mut failures, GemPerpetualRefreshStep::Positions, positions);
        record_result(&mut failures, GemPerpetualRefreshStep::Transactions, transactions);
        record_result(&mut failures, GemPerpetualRefreshStep::Asset, asset);
        failures
    }
}

impl GemPerpetualDetailsService {
    fn remember_period(&self, period: ChartPeriod) {
        if self.preferences.get_perpetual_chart_period() != period {
            self.preferences.set_perpetual_chart_period(period).ok();
        }
    }

    async fn sync_positions(&self) -> Result<(), GemServiceError> {
        self.perpetuals.sync_current_positions().await
    }

    async fn sync_transactions(&self, asset_id: AssetId) -> Result<(), GemServiceError> {
        self.transactions.sync_wallet(self.session.current_wallet_id()?, Some(asset_id)).await
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use gem_hypercore::models::metadata::perpetual_asset_id;
    use primitives::perpetual::PerpetualBalance;
    use primitives::{AccountStatuses, AddressStatus, Chain, Wallet};

    use super::super::testkit::PerpetualTestkit;
    use super::*;
    use crate::services::assets::model::GemHeaderActions;

    #[test]
    fn test_an_account_its_own_key_cannot_sign_for_allows_no_actions() {
        for (chain, status, allows_actions) in [
            (Chain::HyperCore, AddressStatus::ExternallyControlled, false),
            (Chain::HyperCore, AddressStatus::SmartAccount7702, true),
            (Chain::Tron, AddressStatus::ExternallyControlled, true),
        ] {
            let testkit = PerpetualTestkit::new();
            let wallet = Wallet::mock();
            testkit.wallet_preferences.set_account_statuses(wallet.id.clone(), &[AccountStatuses::mock(chain, vec![status])]).unwrap();
            let service = testkit.details_service().service;

            let balance = PerpetualBalance {
                available: 50.0,
                reserved: 0.0,
                withdrawable: 50.0,
            };
            let Some(GemHeaderActions::Buttons { buttons }) = service.perpetuals.balance_header(wallet.clone(), Some(balance)).actions else {
                panic!("a wallet that signs shows the buttons")
            };

            assert_eq!(buttons.iter().map(|button| button.is_enabled).collect::<Vec<_>>(), vec![allows_actions; 2], "{chain:?} {status:?}");
            assert_eq!(service.details(wallet.id, Perpetual::mock(), Asset::mock(), vec![], vec![]).allows_actions, allows_actions, "{chain:?} {status:?}");
        }
    }

    #[test]
    fn test_every_refresh_asks_for_the_transactions_of_the_asset_it_names() {
        block_on(async {
            let testkit = PerpetualTestkit::new().details_service();

            let failures = testkit.service.refresh(Chain::HyperCore.as_asset_id()).await;

            let steps: Vec<GemPerpetualRefreshStep> = failures.iter().map(|failure| failure.step).collect();
            assert!(steps.contains(&GemPerpetualRefreshStep::Transactions), "a later take profit never arrives without this one");
            let paths = testkit.provider.requested_paths();
            assert!(paths.iter().any(|path| path.contains("devices/transactions") && path.contains("asset_id=hypercore")), "{paths:?}");
        })
    }

    #[test]
    fn test_refresh() {
        block_on(async {
            let testkit = PerpetualTestkit::new().details_service();

            testkit.service.refresh(perpetual_asset_id("CAKE")).await;

            let asset_paths: Vec<String> = testkit.provider.requested_paths().into_iter().filter(|path| path.starts_with("/v1/assets/")).collect();
            assert_eq!(asset_paths, vec!["/v1/assets/hypercore_perpetual::CAKE"]);
        })
    }

    #[test]
    fn test_a_candle_load_remembers_the_period_it_was_asked_for() {
        block_on(async {
            let testkit = PerpetualTestkit::new().details_service();

            testkit
                .service
                .candles(GemCandleRequest {
                    symbol: "BTC".to_string(),
                    period: ChartPeriod::Month,
                })
                .await;

            assert_eq!(testkit.service.chart_period(), ChartPeriod::Month, "the next perpetual chart opens on the period that was loaded last");
        })
    }

    #[test]
    fn test_a_wallet_without_a_hypercore_account_reports_nothing_for_its_positions() {
        block_on(async {
            let testkit = PerpetualTestkit::new().details_service();

            let failures = testkit.service.refresh(Chain::HyperCore.as_asset_id()).await;

            assert!(!failures.iter().any(|failure| failure.step == GemPerpetualRefreshStep::Positions), "{failures:?}");
        })
    }

    #[test]
    fn test_without_a_current_wallet_only_the_transactions_fail_for_that_reason() {
        block_on(async {
            let testkit = PerpetualTestkit::new().details_service();
            testkit.session.set_current_wallet_id(None).unwrap();

            let failures = testkit.service.refresh(Chain::HyperCore.as_asset_id()).await;

            let transactions = failures.iter().find(|failure| failure.step == GemPerpetualRefreshStep::Transactions).unwrap();
            assert!(transactions.message.contains("no current wallet"), "{transactions:?}");
        })
    }
}
