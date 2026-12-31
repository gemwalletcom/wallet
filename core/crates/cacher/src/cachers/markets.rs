use std::error::Error;

use async_trait::async_trait;
use primitives::{ChartPeriod, ChartValue, MarketMetric, Markets};

use crate::{CacheKey, CacherClient};

#[async_trait]
pub trait MarketsCacher: Send + Sync {
    async fn markets(&self) -> Result<Option<Markets>, Box<dyn Error + Send + Sync>>;
    async fn set_markets(&self, markets: &Markets) -> Result<(), Box<dyn Error + Send + Sync>>;
    async fn market_chart(&self, metric: MarketMetric, period: ChartPeriod) -> Result<Option<Vec<ChartValue>>, Box<dyn Error + Send + Sync>>;
    async fn set_market_chart(&self, metric: MarketMetric, period: ChartPeriod, values: &[ChartValue]) -> Result<(), Box<dyn Error + Send + Sync>>;
}

#[async_trait]
impl MarketsCacher for CacherClient {
    async fn markets(&self) -> Result<Option<Markets>, Box<dyn Error + Send + Sync>> {
        self.get(CacheKey::Markets).await
    }

    async fn set_markets(&self, markets: &Markets) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.set(CacheKey::Markets, markets).await
    }

    async fn market_chart(&self, metric: MarketMetric, period: ChartPeriod) -> Result<Option<Vec<ChartValue>>, Box<dyn Error + Send + Sync>> {
        self.get(CacheKey::MarketChart(metric.as_ref(), period.as_ref())).await
    }

    async fn set_market_chart(&self, metric: MarketMetric, period: ChartPeriod, values: &[ChartValue]) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.set(CacheKey::MarketChart(metric.as_ref(), period.as_ref()), &values).await
    }
}
