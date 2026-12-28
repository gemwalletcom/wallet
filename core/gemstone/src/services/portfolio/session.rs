use primitives::currency::Currency;
use primitives::{AssetId, ChartPeriod, PortfolioChartType, PortfolioData, PortfolioType, WalletId};

use super::model::GemPortfolioAsset;
use super::rules;
use crate::models::list::GemListRow;
use crate::models::state::{GemLoad, GemLoadState};
use crate::services::chart::{GemChartData, GemChartZoom, rules as chart_rules};
use crate::services::error::GemServiceError;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemPortfolioRequest {
    pub wallet_id: Option<WalletId>,
    pub portfolio_type: PortfolioType,
    pub period: ChartPeriod,
    pub currency: Currency,
    pub asset_id: Option<AssetId>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemPortfolioLoad {
    pub period: ChartPeriod,
    pub periods: Vec<ChartPeriod>,
    pub state: GemLoadState,
    pub data: Option<PortfolioData>,
}

impl GemPortfolioLoad {
    fn loading(period: ChartPeriod) -> Self {
        Self {
            period,
            periods: rules::wallet_periods(),
            state: GemLoadState::Loading,
            data: None,
        }
    }

    fn reloading(&self, period: ChartPeriod) -> Self {
        Self {
            periods: self.periods.clone(),
            ..Self::loading(period)
        }
    }

    fn received(&self, period: ChartPeriod, state: GemLoadState, data: Option<PortfolioData>) -> Self {
        let shown = GemLoad {
            state: self.state.clone(),
            value: self.data.clone(),
        }
        .data(state.into_result(data));
        Self {
            period,
            periods: match shown.value.as_ref().map(|data| data.available_periods.clone()) {
                Some(periods) if !periods.is_empty() => periods,
                _ => self.periods.clone(),
            },
            state: shown.state,
            data: shown.value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemPortfolioResult {
    pub request: GemPortfolioRequest,
    pub state: GemLoadState,
    pub data: Option<PortfolioData>,
    pub assets: Vec<GemPortfolioAsset>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
#[allow(clippy::large_enum_variant)]
pub enum GemPortfolioPhase {
    Loading,
    Data { chart: GemChartData },
    NoData,
    Failed { error: GemServiceError },
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemPortfolioViewState {
    pub portfolio_type: PortfolioType,
    pub period: ChartPeriod,
    pub chart_type: PortfolioChartType,
    pub periods: Vec<ChartPeriod>,
    pub currency: Currency,
    pub phase: GemPortfolioPhase,
    pub statistics: Vec<GemListRow>,
    pub assets: Vec<GemPortfolioAsset>,
    pub is_refreshing: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemPortfolioSession {
    pub wallet_id: Option<WalletId>,
    pub currency: Currency,
    pub portfolio_type: PortfolioType,
    pub period: ChartPeriod,
    pub chart_type: PortfolioChartType,
    pub wallet: GemPortfolioLoad,
    pub perpetuals: GemPortfolioLoad,
    pub assets: Vec<GemPortfolioAsset>,
    pub asset_id: Option<AssetId>,
    pub is_refreshing: bool,
    pub zoom: GemChartZoom,
}

#[uniffi::export]
impl GemPortfolioSession {
    pub fn on_select_type(&self, portfolio_type: PortfolioType) -> Self {
        if portfolio_type == self.portfolio_type {
            return self.clone();
        }
        Self {
            portfolio_type,
            chart_type: rules::default_chart_type(portfolio_type),
            zoom: GemChartZoom::default(),
            ..self.clone()
        }
        .settled()
    }

    pub fn on_select_chart_type(&self, chart_type: PortfolioChartType) -> Self {
        if chart_type == self.chart_type {
            return self.clone();
        }
        Self {
            chart_type,
            zoom: GemChartZoom::default(),
            ..self.clone()
        }
    }

    pub fn on_zoom(&self, magnification: f64, anchor: f64) -> Self {
        Self {
            zoom: self.zoom.magnified(magnification, anchor, self.points()),
            ..self.clone()
        }
    }

    pub fn on_pan(&self, fraction: f64) -> Self {
        Self {
            zoom: self.zoom.panned(fraction, self.points()),
            ..self.clone()
        }
    }

    pub fn on_select_period(&self, period: ChartPeriod) -> Self {
        if period == self.period {
            return self.clone();
        }
        Self {
            period,
            wallet: self.wallet.reloading(period),
            perpetuals: self.perpetuals.reloading(period),
            zoom: GemChartZoom::default(),
            ..self.clone()
        }
    }

    pub fn on_select_asset(&self, asset_id: AssetId) -> Self {
        Self {
            asset_id: Some(asset_id).filter(|asset_id| self.asset_id.as_ref() != Some(asset_id)),
            wallet: self.wallet.reloading(self.period),
            zoom: GemChartZoom::default(),
            ..self.clone()
        }
    }

    pub fn on_select_wallet(&self, wallet_id: WalletId, currency: Currency) -> Self {
        if self.wallet_id.as_ref() == Some(&wallet_id) && currency == self.currency {
            return self.clone();
        }
        Self::new(Some(wallet_id), currency, self.portfolio_type, self.period, self.chart_type)
    }

    pub fn on_result(&self, result: GemPortfolioResult) -> Self {
        if !self.accepts(&result.request) {
            return self.clone();
        }
        let portfolio_type = result.request.portfolio_type;
        let received = self.with_load(portfolio_type, self.load(portfolio_type).received(result.request.period, result.state, result.data));
        let received = match portfolio_type {
            PortfolioType::Wallet => Self { assets: result.assets, ..received },
            PortfolioType::Perpetuals => received,
        };
        if let Some(asset_id) = received.asset_id.clone().filter(|asset_id| !received.assets.iter().any(|asset| asset.asset_id == *asset_id)) {
            return received.on_select_asset(asset_id);
        }
        match portfolio_type == self.portfolio_type {
            true => Self { is_refreshing: false, ..received }.settled(),
            false => received,
        }
    }

    pub fn on_refresh(&self) -> Self {
        Self { is_refreshing: true, ..self.clone() }
    }

    pub fn request(&self) -> GemPortfolioRequest {
        GemPortfolioRequest {
            wallet_id: self.wallet_id.clone(),
            portfolio_type: self.portfolio_type,
            period: self.period,
            currency: self.currency.clone(),
            asset_id: self.asset_id.clone(),
        }
    }

    pub fn needs_load(&self) -> bool {
        if self.wallet_id.is_none() {
            return false;
        }
        let load = self.load(self.portfolio_type);
        self.is_refreshing || load.state == GemLoadState::Loading || load.period != self.period
    }

    pub fn view_state(&self) -> GemPortfolioViewState {
        let load = self.load(self.portfolio_type);
        let currency = rules::portfolio_currency(self.portfolio_type, self.currency.clone());
        GemPortfolioViewState {
            portfolio_type: self.portfolio_type,
            period: self.period,
            chart_type: self.chart_type,
            periods: load.periods.clone(),
            statistics: rules::statistic_rows(load.data.as_ref().map(|data| data.statistics.clone()).unwrap_or_default(), currency.clone()),
            assets: self.shown_assets(),
            phase: self.phase(load),
            is_refreshing: self.is_refreshing,
            currency,
        }
    }
}

impl GemPortfolioSession {
    pub fn new(wallet_id: Option<WalletId>, currency: Currency, portfolio_type: PortfolioType, period: ChartPeriod, chart_type: PortfolioChartType) -> Self {
        Self {
            wallet_id,
            currency,
            portfolio_type,
            period,
            chart_type,
            wallet: GemPortfolioLoad::loading(period),
            perpetuals: GemPortfolioLoad::loading(period),
            assets: vec![],
            asset_id: None,
            is_refreshing: false,
            zoom: GemChartZoom::default(),
        }
    }

    fn load(&self, portfolio_type: PortfolioType) -> &GemPortfolioLoad {
        match portfolio_type {
            PortfolioType::Wallet => &self.wallet,
            PortfolioType::Perpetuals => &self.perpetuals,
        }
    }

    fn with_load(&self, portfolio_type: PortfolioType, load: GemPortfolioLoad) -> Self {
        match portfolio_type {
            PortfolioType::Wallet => Self { wallet: load, ..self.clone() },
            PortfolioType::Perpetuals => Self { perpetuals: load, ..self.clone() },
        }
    }

    fn settled(self) -> Self {
        match rules::fallback_period(self.period, &self.load(self.portfolio_type).periods) {
            Some(period) => self.on_select_period(period),
            None => self,
        }
    }

    fn accepts(&self, request: &GemPortfolioRequest) -> bool {
        request.wallet_id == self.wallet_id && request.currency == self.currency && request.period == self.period && request.asset_id == self.asset_id
    }

    fn shown_assets(&self) -> Vec<GemPortfolioAsset> {
        match self.portfolio_type {
            PortfolioType::Wallet => self
                .assets
                .iter()
                .map(|asset| GemPortfolioAsset {
                    is_selected: self.asset_id.as_ref() == Some(&asset.asset_id),
                    ..asset.clone()
                })
                .collect(),
            PortfolioType::Perpetuals => vec![],
        }
    }

    fn points(&self) -> usize {
        self.load(self.portfolio_type).data.as_ref().and_then(|data| self.chart(data)).map_or(0, |chart| chart.values.len())
    }

    fn chart(&self, data: &PortfolioData) -> Option<GemChartData> {
        rules::portfolio_chart_data(data.clone(), self.portfolio_type, self.chart_type, self.period, self.currency.clone())
    }

    fn phase(&self, load: &GemPortfolioLoad) -> GemPortfolioPhase {
        match (&load.state, &load.data) {
            (GemLoadState::Loading, _) => GemPortfolioPhase::Loading,
            (_, Some(data)) => match self.chart(data) {
                Some(chart) => GemPortfolioPhase::Data {
                    chart: chart_rules::zoomed_chart(chart, self.zoom),
                },
                None => GemPortfolioPhase::NoData,
            },
            (GemLoadState::Error { error: GemServiceError::Offline }, None) => GemPortfolioPhase::Failed { error: GemServiceError::Offline },
            (GemLoadState::Error { .. }, None) => GemPortfolioPhase::NoData,
            (GemLoadState::NoData | GemLoadState::Data, None) => GemPortfolioPhase::NoData,
        }
    }
}

#[uniffi::export]
pub fn portfolio_session(portfolio_type: PortfolioType) -> GemPortfolioSession {
    GemPortfolioSession::new(None, Currency::USD, portfolio_type, ChartPeriod::All, rules::default_chart_type(portfolio_type))
}

#[cfg(test)]
mod tests {
    use primitives::{Asset, Chain, ChartDateValue, PortfolioChartData, PortfolioStatistic};

    use super::*;
    use crate::services::assets::rules::{asset_row, wallet_asset_row_style};

    fn session() -> GemPortfolioSession {
        portfolio_session(PortfolioType::Wallet).on_select_wallet(WalletId::Multicoin("0x1".to_string()), Currency::USD)
    }

    fn loaded(request: GemPortfolioRequest, data: PortfolioData) -> GemPortfolioResult {
        GemPortfolioResult {
            request,
            state: GemLoadState::Data,
            data: Some(data),
            assets: vec![],
        }
    }

    fn failed(request: GemPortfolioRequest, error: GemServiceError) -> GemPortfolioResult {
        GemPortfolioResult {
            request,
            state: GemLoadState::Error { error },
            data: None,
            assets: vec![],
        }
    }

    fn asset(chain: Chain) -> GemPortfolioAsset {
        GemPortfolioAsset {
            asset_id: chain.as_asset_id(),
            row: asset_row(&Asset::from_chain(chain), wallet_asset_row_style()),
            is_selected: false,
        }
    }

    fn data(periods: Vec<ChartPeriod>) -> PortfolioData {
        PortfolioData {
            charts: vec![PortfolioChartData {
                chart_type: PortfolioChartType::Value,
                values: vec![ChartDateValue::mock(0, 1.0), ChartDateValue::mock(1, 2.0)],
            }],
            statistics: vec![PortfolioStatistic::Volume { value: 10.0 }],
            available_periods: periods,
        }
    }

    #[test]
    fn test_a_result_for_another_selection_never_reaches_the_screen() {
        let selected = session().on_select_period(ChartPeriod::Week);
        let stale = GemPortfolioRequest {
            wallet_id: selected.wallet_id.clone(),
            portfolio_type: PortfolioType::Wallet,
            period: ChartPeriod::All,
            currency: Currency::USD,
            asset_id: None,
        };

        assert_eq!(selected.on_result(loaded(stale, data(vec![ChartPeriod::Week]))), selected, "the period moved on before the answer arrived");
        assert_eq!(
            selected.on_result(failed(
                GemPortfolioRequest {
                    currency: Currency::EUR,
                    ..selected.request()
                },
                GemServiceError::Core { msg: "offline".to_string() }
            )),
            selected,
            "another currency's failure is not this one's"
        );
        assert_eq!(
            selected.on_result(loaded(
                GemPortfolioRequest {
                    wallet_id: Some(WalletId::Multicoin("0x2".to_string())),
                    ..selected.request()
                },
                data(vec![ChartPeriod::Week])
            )),
            selected,
            "another wallet's portfolio is not this wallet's"
        );
    }

    #[test]
    fn test_selecting_an_asset_asks_for_its_chart_and_selecting_it_again_shows_them_all() {
        let session = session();
        let (bitcoin, litecoin) = (Chain::Bitcoin.as_asset_id(), Chain::Litecoin.as_asset_id());
        let answer = |session: &GemPortfolioSession, chains: &[Chain]| {
            session.on_result(GemPortfolioResult {
                assets: chains.iter().copied().map(asset).collect(),
                ..loaded(session.request(), data(vec![ChartPeriod::All]))
            })
        };
        let selected_assets = |session: &GemPortfolioSession| session.view_state().assets.into_iter().filter(|asset| asset.is_selected).map(|asset| asset.asset_id).collect::<Vec<_>>();
        let shown = answer(&session, &[Chain::Bitcoin, Chain::Litecoin]);
        assert!(!shown.needs_load());
        assert_eq!(selected_assets(&shown), vec![]);

        let selected = shown.on_select_asset(bitcoin.clone());
        assert_eq!(selected.request().asset_id, Some(bitcoin.clone()));
        assert!(selected.needs_load());
        assert_eq!(selected.view_state().assets.len(), 2, "the other assets stay on the screen");
        assert_eq!(selected_assets(&selected), vec![bitcoin.clone()]);
        assert_eq!(selected.on_result(loaded(shown.request(), data(vec![ChartPeriod::All]))), selected, "the answer for all assets is not this one's");

        assert_eq!(selected_assets(&selected.on_select_asset(litecoin.clone())), vec![litecoin]);
        let all = selected.on_select_asset(bitcoin);
        assert_eq!(all.request().asset_id, None);
        assert!(all.needs_load());

        assert_eq!(selected.on_select_period(ChartPeriod::Week).asset_id, selected.asset_id, "another period keeps the asset");
        assert_eq!(selected.on_select_type(PortfolioType::Perpetuals).view_state().assets, vec![], "perpetuals have no split");

        let sold = answer(&selected, &[Chain::Litecoin]);
        assert_eq!(sold.request().asset_id, None, "an asset the wallet no longer holds cannot stay selected");
        assert!(sold.needs_load());
    }

    #[test]
    fn test_on_pan() {
        let session = session();
        let charts = vec![PortfolioChartData {
            chart_type: PortfolioChartType::Value,
            values: ChartDateValue::mock_series(140),
        }];
        let shown = session.on_result(loaded(session.request(), PortfolioData { charts, ..data(vec![ChartPeriod::All]) }));

        assert_eq!(shown.on_zoom(4.0, 1.0).on_pan(0.4).zoom, GemChartZoom { scale: 4.0, offset: 0.1 });
    }

    #[test]
    fn test_on_zoom() {
        let session = session();
        let charts = vec![PortfolioChartData {
            chart_type: PortfolioChartType::Value,
            values: ChartDateValue::mock_series(140),
        }];
        let portfolio = PortfolioData { charts, ..data(vec![ChartPeriod::All]) };
        let zoomed = session.on_result(loaded(session.request(), portfolio.clone())).on_zoom(100.0, 1.0);

        assert_eq!(zoomed.zoom, GemChartZoom { scale: 10.0, offset: 0.0 }, "the session clamps against the chart it shows");
        assert_eq!(session.on_zoom(4.0, 1.0).zoom, GemChartZoom::default(), "nothing loaded, nothing to zoom");
        assert_eq!(zoomed.on_refresh().on_result(loaded(zoomed.request(), portfolio)).zoom, zoomed.zoom, "a refresh keeps the zoom");
        assert_eq!(zoomed.on_select_type(zoomed.portfolio_type).zoom, zoomed.zoom, "re-selecting the shown type keeps the zoom");
        assert_eq!(zoomed.on_select_chart_type(PortfolioChartType::Pnl).zoom, GemChartZoom::default(), "another chart starts unzoomed");
    }

    #[test]
    fn test_each_type_opens_on_its_own_chart() {
        let wallet = session();
        let perpetuals = wallet.on_select_type(PortfolioType::Perpetuals);

        assert_eq!(wallet.chart_type, PortfolioChartType::Value);
        assert_eq!(perpetuals.chart_type, PortfolioChartType::Pnl);
        assert_eq!(perpetuals.on_select_type(PortfolioType::Wallet).chart_type, PortfolioChartType::Value);
        assert_eq!(
            wallet.on_select_chart_type(PortfolioChartType::Pnl).on_select_period(ChartPeriod::Week).chart_type,
            PortfolioChartType::Pnl,
            "a period change keeps the chosen chart"
        );
    }

    #[test]
    fn test_a_period_the_portfolio_does_not_offer_falls_back_to_the_first_one() {
        let session = session();
        let shown = session.on_result(loaded(session.request(), data(vec![ChartPeriod::Day, ChartPeriod::Week])));

        assert_eq!(shown.period, ChartPeriod::Day);
        assert!(shown.needs_load(), "the fallback period has nothing shown yet");
        assert_eq!(shown.view_state().periods, vec![ChartPeriod::Day, ChartPeriod::Week]);
    }

    #[test]
    fn test_an_answer_for_the_other_type_keeps_the_shown_periods() {
        let wallet = session().on_select_period(ChartPeriod::Week).on_refresh();
        let perpetuals = GemPortfolioRequest {
            portfolio_type: PortfolioType::Perpetuals,
            ..wallet.request()
        };
        let landed = wallet.on_result(loaded(perpetuals, data(vec![ChartPeriod::Day, ChartPeriod::All])));

        assert_eq!(landed.period, ChartPeriod::Week, "the wallet chart keeps its period");
        assert_eq!(landed.view_state().periods, rules::wallet_periods());
        assert!(landed.view_state().is_refreshing, "the wallet refresh is still running");

        let switched = landed.on_select_type(PortfolioType::Perpetuals);
        assert_eq!(switched.period, ChartPeriod::Day, "the perpetuals tab falls back to a period it offers");
        assert_eq!(switched.view_state().periods, vec![ChartPeriod::Day, ChartPeriod::All]);
    }

    #[test]
    fn test_each_type_keeps_its_own_load() {
        let session = session();
        let shown = session.on_result(loaded(session.request(), data(vec![ChartPeriod::All])));

        assert!(!shown.needs_load());
        let perpetuals = shown.on_select_type(PortfolioType::Perpetuals);
        assert!(perpetuals.needs_load(), "the perpetual portfolio has not shown yet");
        assert!(!perpetuals.on_select_type(PortfolioType::Wallet).needs_load(), "switching back shows what is already there");
        assert_eq!(perpetuals.view_state().currency, Currency::USD);
    }

    #[test]
    fn test_a_failure_after_a_load_keeps_the_portfolio_on_screen() {
        let session = session();
        let error = GemServiceError::Offline;
        let shown = session.on_result(loaded(session.request(), data(vec![ChartPeriod::All])));

        assert!(matches!(session.on_result(failed(session.request(), error.clone())).view_state().phase, GemPortfolioPhase::Failed { .. }));
        assert!(!matches!(shown.on_result(failed(shown.request(), error)).view_state().phase, GemPortfolioPhase::Failed { .. }));
        assert_eq!(
            session.on_result(failed(session.request(), GemServiceError::Api { msg: "Not found".to_string() })).view_state().phase,
            GemPortfolioPhase::NoData,
            "server text never reaches the chart; only being offline is an error"
        );
    }

    #[test]
    fn test_a_refresh_asks_again_and_stops_when_the_answer_lands() {
        let session = session();
        let shown = session.on_result(loaded(session.request(), data(vec![ChartPeriod::All])));
        let refreshing = shown.on_refresh();

        assert!(refreshing.needs_load());
        assert!(refreshing.view_state().is_refreshing);
        assert!(!refreshing.on_result(loaded(refreshing.request(), data(vec![ChartPeriod::All]))).view_state().is_refreshing);
        assert!(
            !refreshing.on_result(failed(refreshing.request(), GemServiceError::Core { msg: "offline".to_string() })).view_state().is_refreshing,
            "a failed refresh stops the spinner too"
        );
    }

    #[test]
    fn test_a_failed_load_waits_for_a_refresh() {
        let session = session();
        let failed = session.on_result(failed(session.request(), GemServiceError::Offline));

        assert!(!failed.needs_load(), "a failed load is not asked again on its own");
        assert!(failed.on_refresh().needs_load(), "a refresh asks again after a failed load");
    }

    #[test]
    fn test_a_wallet_change_starts_over_and_reselecting_the_same_wallet_does_not() {
        let session = session();
        let shown = session.on_result(loaded(session.request(), data(vec![ChartPeriod::All])));

        assert_eq!(shown.on_select_wallet(shown.wallet_id.clone().unwrap(), Currency::USD), shown);
        assert!(!portfolio_session(PortfolioType::Wallet).needs_load(), "there is nothing to load before a wallet is known");
        let switched = shown.on_select_wallet(WalletId::Multicoin("0x2".to_string()), Currency::USD);
        assert!(switched.needs_load());
        assert_eq!(switched.view_state().phase, GemPortfolioPhase::Loading);
    }
}
