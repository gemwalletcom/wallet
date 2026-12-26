pub mod model;
mod rules;

use std::sync::Arc;

use primitives::{ChartPeriod, Currency, MarketMetric, Wallet};

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::models::state::GemLoadState;
use crate::services::chart::session::{GemChartPhase, GemChartRequest, GemChartResult, GemChartSession};
use crate::services::chart::{GemChart, GemChartValueType, rules as chart_rules};
use crate::services::error::GemServiceError;
use crate::services::price::GemPriceService;
use crate::services::search::{GemSearchService, rules as search_rules};
pub use model::{GemExplore, GemExploreAssetItem, GemExploreLayout, GemExploreList, GemExploreSection, GemExploreStat, GemExploreStatContent};

const DEFAULT_CHART_PERIOD: ChartPeriod = ChartPeriod::Month;

#[derive(uniffi::Object)]
pub struct GemExploreService {
    api: Arc<GemDeviceApiClient>,
    search: Arc<GemSearchService>,
    price: Arc<GemPriceService>,
}

#[uniffi::export]
impl GemExploreService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemDeviceApiClient>, search: Arc<GemSearchService>, price: Arc<GemPriceService>) -> Self {
        Self { api, search, price }
    }

    pub async fn refresh(&self, wallet: Wallet, explore: GemExplore) -> GemExplore {
        rules::refreshed(explore, self.load_sections(&wallet).await)
    }

    pub fn new_chart_session(&self, metric: MarketMetric) -> GemChartSession {
        GemChartSession::new(DEFAULT_CHART_PERIOD, self.price.currency()).with_metric(metric)
    }

    pub fn chart_phase(&self, session: GemChartSession) -> GemChartPhase {
        session.phase(None, 0)
    }

    pub async fn load_chart(&self, metric: MarketMetric, period: ChartPeriod, currency: Currency) -> GemChartResult {
        let chart = self.chart(metric, period, currency.clone()).await;
        GemChartResult {
            request: GemChartRequest::Chart { period, currency },
            rate: None,
            state: GemLoadState::of(&chart),
            chart: chart.ok(),
            candles: vec![],
        }
    }
}

impl GemExploreService {
    async fn chart(&self, metric: MarketMetric, period: ChartPeriod, currency: Currency) -> Result<GemChart, GemServiceError> {
        let values = self.api.client.get_explore_chart(metric, period).await.map_err(GemApiError::from)?;
        let rate = match chart_rules::metric_value_type(metric) {
            GemChartValueType::Index => 1.0,
            GemChartValueType::Price | GemChartValueType::PriceChange | GemChartValueType::MarketValue => self.price.required_rate(currency).await?.rate,
        };
        let values = chart_rules::converted_values(values, rate);
        Ok(GemChart {
            base_value: chart_rules::base_value(&values),
            values,
            current: None,
        })
    }

    async fn load_sections(&self, wallet: &Wallet) -> Result<Vec<GemExploreSection>, GemServiceError> {
        let response = self.api.client.get_explore().await.map_err(GemApiError::from)?;
        let assets = rules::assets(&response);
        self.search.add_assets(wallet, &assets).await?;
        let rate = self.price.required_rate(self.price.currency()).await?;
        let prices = self.price.prices(search_rules::asset_ids(&assets)).await?;
        Ok(rules::sections(&response, &prices, &rate))
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use primitives::{Chain, FiatRate};

    use super::*;
    use crate::formatted_number::GemFormattedNumber;
    use crate::precision::GemCurrencyStyle;
    use crate::services::assets::model::{GemAssetItemTrailing, GemRowText};
    use crate::services::search::testkit::SearchTestkit;
    use crate::testkit::TestAlienProvider;

    const EXPLORE: &str = include_str!("../../../../crates/gem_api/testdata/explore.json");

    fn explore_service(search: GemSearchService, provider: Arc<TestAlienProvider>, price: Arc<GemPriceService>) -> GemExploreService {
        GemExploreService::new(Arc::new(GemDeviceApiClient::mock(provider)), Arc::new(search), price)
    }

    fn loading() -> GemExplore {
        GemExplore {
            state: GemLoadState::Loading,
            sections: vec![],
        }
    }

    #[test]
    fn test_refresh_saves_the_listed_assets_so_they_open() {
        block_on(async {
            let SearchTestkit {
                service: search,
                provider,
                wallet,
                asset_store,
                price,
                prices,
                balances,
                ..
            } = SearchTestkit::with_bodies(&[("/v1/devices/explore", EXPLORE)]);
            let service = explore_service(search, provider.clone(), price);

            let explore = service.refresh(wallet.clone(), loading()).await;

            assert_eq!(explore.state, GemLoadState::Data);
            assert_eq!(explore.sections.len(), 3);
            assert_eq!(provider.requested_paths(), vec!["/v1/devices/explore".to_string()]);
            assert_eq!(asset_store.asset_writes.lock().unwrap().iter().flatten().count(), 2);
            assert_eq!(prices.prices.lock().unwrap().len(), 2);
            assert_eq!(balances.added_balances.lock().unwrap().first().map(|added| added.0.clone()), Some(wallet.id));
        })
    }

    #[test]
    fn test_values_convert_once_with_the_rate_the_app_holds() {
        block_on(async {
            let SearchTestkit {
                service: search,
                provider,
                wallet,
                price,
                prices,
                ..
            } = SearchTestkit::with_bodies(&[("/v1/devices/explore", EXPLORE)]);
            prices.rates.lock().unwrap().push(FiatRate { symbol: Currency::EUR, rate: 0.5 });
            price.change_currency(Currency::EUR).await.unwrap();
            let service = explore_service(search, provider, price);

            let explore = service.refresh(wallet, loading()).await;

            let saved = prices.saved.lock().unwrap().clone();
            let zcash = saved.iter().flat_map(|(_, updates)| updates).find(|update| update.asset_id == Chain::Zcash.as_asset_id()).cloned().unwrap();
            assert_eq!((zcash.price_usd, zcash.price), (895.54, 447.77));
            let Some(GemExploreSection::Assets { items, .. }) = explore.sections.last() else {
                panic!("the gainers section comes last");
            };
            assert_eq!(items[0].row.subtitle, Some(GemRowText::neutral_number(GemFormattedNumber::currency(447.77, Currency::EUR, GemCurrencyStyle::Short))));
            assert_eq!(
                items[0].row.trailing,
                GemAssetItemTrailing::Value {
                    value: GemRowText::number(GemFormattedNumber::currency(7_300_000_000.0, Currency::EUR, GemCurrencyStyle::Abbreviated)),
                    extra: None,
                }
            );
        })
    }

    #[test]
    fn test_a_market_chart_converts_values_with_the_rate_the_app_holds_and_never_the_index() {
        block_on(async {
            let values = r#"[{"timestamp": 1, "value": 32.0}, {"timestamp": 2, "value": 64.0}]"#;
            let SearchTestkit {
                service: search, provider, price, prices, ..
            } = SearchTestkit::with_bodies(&[("/v1/devices/explore/charts/marketCap", values), ("/v1/devices/explore/charts/fearGreed", values)]);
            prices.rates.lock().unwrap().push(FiatRate { symbol: Currency::EUR, rate: 0.5 });
            price.change_currency(Currency::EUR).await.unwrap();
            let service = explore_service(search, provider.clone(), price);

            let mut shown = vec![];
            for metric in [MarketMetric::MarketCap, MarketMetric::FearGreed] {
                let session = service.new_chart_session(metric);
                let session = session.on_result(service.load_chart(metric, session.period, session.currency.clone()).await);
                let GemChartPhase::Data { data } = service.chart_phase(session) else {
                    panic!("the chart shows");
                };
                shown.push(data.header.unwrap().value);
            }

            assert_eq!(shown, vec![GemFormattedNumber::currency(32.0, Currency::EUR, GemCurrencyStyle::Abbreviated), GemFormattedNumber::count(64)]);
            assert_eq!(
                provider.requested_paths(),
                vec!["/v1/devices/explore/charts/marketCap?period=month".to_string(), "/v1/devices/explore/charts/fearGreed?period=month".to_string()]
            );
        })
    }

    #[test]
    fn test_a_failed_refresh_saves_nothing() {
        block_on(async {
            let SearchTestkit {
                service: search,
                provider,
                wallet,
                asset_store,
                price,
                ..
            } = SearchTestkit::with_status(503);
            let service = explore_service(search, provider, price);

            let explore = service.refresh(wallet, loading()).await;

            let GemLoadState::Error { .. } = explore.state else {
                panic!("a refresh with nothing on screen shows the error");
            };
            assert!(asset_store.asset_writes.lock().unwrap().is_empty());
        })
    }
}
