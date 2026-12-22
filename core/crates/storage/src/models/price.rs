use diesel::prelude::*;
use primitives::{AssetId as PrimitiveAssetId, AssetMarket, AssetPriceInfo, ChartValuePercentage, Price, PriceData, PriceId as PrimitivePriceId, PriceProvider};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

use crate::models::min_max::MinMax;
use crate::repositories::prices_repository::PriceUpdate;

use crate::sql_types::{AssetId, DateTimeRow, PriceId, PriceProviderRow};

#[derive(Debug, Queryable, Selectable, Identifiable, Serialize, Deserialize, Insertable, AsChangeset, Clone)]
#[diesel(table_name = crate::schema::prices)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub(crate) struct PriceRow {
    pub id: PriceId,
    pub provider: PriceProviderRow,
    pub price: f64,
    pub price_change_percentage_24h: Option<f64>,
    pub all_time_high: f64,
    pub all_time_high_date: Option<DateTimeRow>,
    pub all_time_low: f64,
    pub all_time_low_date: Option<DateTimeRow>,
    pub market_cap: Option<f64>,
    pub market_cap_fdv: Option<f64>,
    pub market_cap_rank: Option<i32>,
    pub total_volume: Option<f64>,
    pub circulating_supply: Option<f64>,
    pub total_supply: Option<f64>,
    pub max_supply: Option<f64>,
    pub last_updated_at: DateTimeRow,
}

#[derive(Debug, Selectable, Identifiable, Serialize, Deserialize, Insertable, Clone)]
#[diesel(table_name = crate::schema::prices)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub(crate) struct NewPriceRow {
    pub id: PriceId,
    pub provider: PriceProviderRow,
    pub price: f64,
    pub price_change_percentage_24h: Option<f64>,
    pub all_time_high: f64,
    pub all_time_high_date: Option<DateTimeRow>,
    pub all_time_low: f64,
    pub all_time_low_date: Option<DateTimeRow>,
    pub market_cap: Option<f64>,
    pub market_cap_fdv: Option<f64>,
    pub total_volume: Option<f64>,
    pub circulating_supply: Option<f64>,
    pub total_supply: Option<f64>,
    pub max_supply: Option<f64>,
}

#[derive(Default, AsChangeset)]
#[diesel(table_name = crate::schema::prices)]
#[diesel(treat_none_as_null = false)]
pub struct PricesChangeset {
    all_time_high: Option<f64>,
    all_time_high_date: Option<Option<DateTimeRow>>,
    all_time_low: Option<f64>,
    all_time_low_date: Option<Option<DateTimeRow>>,
}

impl PricesChangeset {
    pub fn from_updates(updates: Vec<PriceUpdate>) -> Self {
        updates.into_iter().fold(Self::default(), |mut acc, update| {
            match update {
                PriceUpdate::AllTimeHigh { value, date } => {
                    acc.all_time_high = Some(value);
                    acc.all_time_high_date = Some(date.map(Into::into));
                }
                PriceUpdate::AllTimeLow { value, date } => {
                    acc.all_time_low = Some(value);
                    acc.all_time_low_date = Some(date.map(Into::into));
                }
            }
            acc
        })
    }
}

impl NewPriceRow {
    pub fn from_price_data(data: PriceData) -> Self {
        Self {
            id: data.id.into(),
            provider: data.provider.into(),
            price: data.price,
            price_change_percentage_24h: data.price_change_percentage_24h,
            all_time_high: data.all_time_high,
            all_time_high_date: data.all_time_high_date.map(Into::into),
            all_time_low: data.all_time_low,
            all_time_low_date: data.all_time_low_date.map(Into::into),
            market_cap: data.market_cap,
            market_cap_fdv: data.market_cap_fdv,
            total_volume: data.total_volume,
            circulating_supply: data.circulating_supply,
            total_supply: data.total_supply,
            max_supply: data.max_supply,
        }
    }
}

#[derive(Debug, Queryable, Selectable, Serialize, Deserialize, Insertable, AsChangeset, Clone)]
#[diesel(table_name = crate::schema::prices_assets)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub(crate) struct PriceAssetRow {
    pub asset_id: AssetId,
    pub price_id: PriceId,
    pub provider: PriceProviderRow,
}

impl PriceAssetRow {
    pub fn new(asset_id: PrimitiveAssetId, price_id: PrimitivePriceId) -> Self {
        PriceAssetRow {
            asset_id: asset_id.into(),
            provider: price_id.provider.into(),
            price_id: price_id.into(),
        }
    }
}

impl PartialEq for PriceAssetRow {
    fn eq(&self, other: &Self) -> bool {
        self.asset_id == other.asset_id && self.price_id == other.price_id
    }
}

impl PartialEq for PriceRow {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for PriceRow {}

impl Hash for PriceRow {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl PriceRow {
    pub(crate) fn merge_extremes_from_charts(&self, extremes: MinMax<f64>) -> Vec<PriceUpdate> {
        let mut updates = Vec::new();
        if let Some(point) = extremes.max
            && point.value >= self.all_time_high
            && (point.value, Some(point.date)) != (self.all_time_high, self.all_time_high_date.map(Into::into))
        {
            updates.push(PriceUpdate::AllTimeHigh { value: point.value, date: Some(point.date) });
        }
        if let Some(point) = extremes.min
            && point.value > 0.0
            && (self.all_time_low == 0.0 || point.value <= self.all_time_low)
            && (point.value, Some(point.date)) != (self.all_time_low, self.all_time_low_date.map(Into::into))
        {
            updates.push(PriceUpdate::AllTimeLow { value: point.value, date: Some(point.date) });
        }
        updates
    }

    pub fn merge_extremes(&self, wire: Option<&PriceRow>) -> Vec<PriceUpdate> {
        let mut updates = Vec::new();

        let mut high = (self.all_time_high, self.all_time_high_date);
        if let Some(w) = wire
            && (w.all_time_high > high.0 || (w.all_time_high == high.0 && w.all_time_high_date.is_some() && w.all_time_high_date != high.1))
        {
            high = (w.all_time_high, w.all_time_high_date);
        }
        if self.price > high.0 {
            high = (self.price, Some(self.last_updated_at));
        }
        if high != (self.all_time_high, self.all_time_high_date) {
            updates.push(PriceUpdate::AllTimeHigh { value: high.0, date: high.1.map(Into::into) });
        }

        let mut low = (self.all_time_low, self.all_time_low_date);
        if let Some(w) = wire
            && w.all_time_low > 0.0
            && (low.0 == 0.0 || w.all_time_low < low.0 || (w.all_time_low == low.0 && w.all_time_low_date.is_some() && w.all_time_low_date != low.1))
        {
            low = (w.all_time_low, w.all_time_low_date);
        }
        if self.price > 0.0 && (low.0 == 0.0 || self.price < low.0) {
            low = (self.price, Some(self.last_updated_at));
        }
        if low != (self.all_time_low, self.all_time_low_date) {
            updates.push(PriceUpdate::AllTimeLow { value: low.0, date: low.1.map(Into::into) });
        }

        updates
    }

    pub fn provider_value(&self) -> PriceProvider {
        self.provider.0
    }

    pub fn provider_price_id(&self) -> &str {
        &self.id.provider_price_id
    }

    pub fn as_primitive(&self) -> Price {
        Price::new(self.price, self.price_change_percentage_24h.unwrap_or(0.0), self.last_updated_at.into(), self.provider_value())
    }

    pub fn as_market_primitive(&self) -> AssetMarket {
        let ath_percentage = if self.all_time_high > 0.0 { Some((self.price - self.all_time_high) / self.all_time_high * 100.0) } else { None };
        let atl_percentage = if self.all_time_low > 0.0 { Some((self.price - self.all_time_low) / self.all_time_low * 100.0) } else { None };
        AssetMarket {
            market_cap: self.market_cap,
            market_cap_fdv: self.market_cap_fdv,
            market_cap_rank: self.market_cap_rank,
            total_volume: self.total_volume,
            circulating_supply: self.circulating_supply,
            total_supply: self.total_supply,
            max_supply: self.max_supply,
            all_time_high: Some(self.all_time_high),
            all_time_high_date: self.all_time_high_date.map(Into::into),
            all_time_high_change_percentage: ath_percentage,
            all_time_low: Some(self.all_time_low),
            all_time_low_date: self.all_time_low_date.map(Into::into),
            all_time_low_change_percentage: atl_percentage,
            all_time_high_value: self.all_time_high_date.map(|d| ChartValuePercentage {
                date: d.into(),
                value: self.all_time_high,
                percentage: ath_percentage.unwrap_or_default(),
            }),
            all_time_low_value: self.all_time_low_date.map(|d| ChartValuePercentage {
                date: d.into(),
                value: self.all_time_low,
                percentage: atl_percentage.unwrap_or_default(),
            }),
        }
    }

    pub(crate) fn scaled(self, scale: f64) -> Self {
        Self {
            price: self.price / scale,
            all_time_high: self.all_time_high / scale,
            all_time_low: self.all_time_low / scale,
            circulating_supply: self.circulating_supply.map(|supply| supply * scale),
            total_supply: self.total_supply.map(|supply| supply * scale),
            max_supply: self.max_supply.map(|supply| supply * scale),
            ..self
        }
    }

    pub fn as_price_asset_info(&self, asset_id: PrimitiveAssetId) -> AssetPriceInfo {
        AssetPriceInfo {
            asset_id,
            price: self.as_primitive(),
            market: self.as_market_primitive(),
        }
    }

    pub fn as_price_data(&self) -> PriceData {
        PriceData {
            id: self.id.0.clone(),
            provider: self.provider_value(),
            provider_price_id: self.provider_price_id().to_string(),
            price: self.price,
            price_change_percentage_24h: self.price_change_percentage_24h,
            all_time_high: self.all_time_high,
            all_time_high_date: self.all_time_high_date.map(Into::into),
            all_time_low: self.all_time_low,
            all_time_low_date: self.all_time_low_date.map(Into::into),
            market_cap: self.market_cap,
            market_cap_fdv: self.market_cap_fdv,
            market_cap_rank: self.market_cap_rank,
            total_volume: self.total_volume,
            circulating_supply: self.circulating_supply,
            total_supply: self.total_supply,
            max_supply: self.max_supply,
            last_updated_at: self.last_updated_at.into(),
        }
    }

    pub fn from_price_data(data: PriceData) -> Self {
        PriceRow {
            id: data.id.into(),
            provider: data.provider.into(),
            price: data.price,
            price_change_percentage_24h: data.price_change_percentage_24h,
            all_time_high: data.all_time_high,
            all_time_high_date: data.all_time_high_date.map(Into::into),
            all_time_low: data.all_time_low,
            all_time_low_date: data.all_time_low_date.map(Into::into),
            market_cap: data.market_cap,
            market_cap_fdv: data.market_cap_fdv,
            market_cap_rank: data.market_cap_rank,
            total_volume: data.total_volume,
            circulating_supply: data.circulating_supply,
            total_supply: data.total_supply,
            max_supply: data.max_supply,
            last_updated_at: data.last_updated_at.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::DateTime;

    fn ts(secs: i64) -> DateTime {
        DateTime::from_timestamp(secs)
    }

    #[test]
    fn test_market_roundtrip() {
        let price = PriceRow {
            market_cap: Some(1_000.0),
            market_cap_fdv: Some(1_500.0),
            total_volume: Some(123.0),
            circulating_supply: Some(20.0),
            total_supply: Some(30.0),
            max_supply: Some(40.0),
            ..PriceRow::new(PriceProvider::Pyth, "x".into(), 50.0, None, 100.0, Some(ts(100)), 10.0, Some(ts(200)), None, None, ts(1000))
        };

        let price_data = price.as_price_data();
        let price_row = PriceRow::from_price_data(price_data);
        let market = price_row.as_market_primitive();

        assert_eq!(market.market_cap, Some(1_000.0));
        assert_eq!(market.market_cap_fdv, Some(1_500.0));
        assert_eq!(market.total_volume, Some(123.0));
        assert_eq!(market.circulating_supply, Some(20.0));
        assert_eq!(market.total_supply, Some(30.0));
        assert_eq!(market.max_supply, Some(40.0));
    }

    #[test]
    fn test_scaled() {
        let price = PriceRow {
            market_cap: Some(1_000.0),
            circulating_supply: Some(20.0),
            ..PriceRow::new(PriceProvider::Pyth, "x".into(), 50.0, Some(2.0), 100.0, Some(ts(100)), 10.0, Some(ts(200)), None, None, ts(1000))
        }
        .scaled(10.0);

        assert_eq!(price.price, 5.0);
        assert_eq!(price.all_time_high, 10.0);
        assert_eq!(price.all_time_low, 1.0);
        assert_eq!(price.circulating_supply, Some(200.0));
        assert_eq!(price.market_cap, Some(1_000.0));
        assert_eq!(price.price_change_percentage_24h, Some(2.0));
    }

    #[test]
    fn test_market_cache_roundtrip_tiny_all_time_low() {
        let price = PriceRow::new(PriceProvider::Coingecko, "x".into(), 0.071183, None, 3.31, Some(ts(100)), 1.401298464324817e-45, Some(ts(200)), None, None, ts(1000));
        let market = price.as_market_primitive();

        let decoded: AssetMarket = serde_json::from_str(&serde_json::to_string(&market).unwrap()).unwrap();

        assert_eq!(decoded, market);
    }

    #[test]
    fn test_merge_extremes() {
        let stored = PriceRow::new(PriceProvider::Pyth, "x".into(), 50.0, None, 100.0, Some(ts(100)), 10.0, Some(ts(200)), None, None, ts(1000));
        assert!(stored.merge_extremes(None).is_empty());

        let stored = PriceRow::new(PriceProvider::Pyth, "x".into(), 5.0, None, 100.0, Some(ts(100)), 10.0, Some(ts(200)), None, None, ts(1000));
        let updates = stored.merge_extremes(None);
        assert_eq!(updates.len(), 1);
        assert!(matches!(updates[0], PriceUpdate::AllTimeLow { value, .. } if value == 5.0));

        let stored = PriceRow::new(PriceProvider::Pyth, "x".into(), 50.0, None, 80.0, Some(ts(100)), 10.0, Some(ts(200)), None, None, ts(1000));
        let wire = PriceRow::new(PriceProvider::Pyth, "x".into(), 50.0, None, 150.0, Some(ts(900)), 0.0, None, None, None, ts(1000));
        let updates = stored.merge_extremes(Some(&wire));
        assert_eq!(updates.len(), 1);
        match &updates[0] {
            PriceUpdate::AllTimeHigh { value, date } => {
                assert_eq!(*value, 150.0);
                assert_eq!(*date, Some(ts(900)));
            }
            _ => panic!("expected AllTimeHigh"),
        }

        let stored = PriceRow::new(PriceProvider::Pyth, "x".into(), 50.0, None, 100.0, Some(ts(100)), 10.0, Some(ts(200)), None, None, ts(1000));
        let wire = PriceRow::new(PriceProvider::Pyth, "x".into(), 50.0, None, 0.0, None, 0.0, None, None, None, ts(1000));
        assert!(stored.merge_extremes(Some(&wire)).is_empty());

        let stored = PriceRow::new(PriceProvider::Pyth, "x".into(), 7.5, None, 100.0, Some(ts(100)), 0.0, None, None, None, ts(1000));
        let updates = stored.merge_extremes(None);
        assert_eq!(updates.len(), 1);
        assert!(matches!(updates[0], PriceUpdate::AllTimeLow { value, .. } if value == 7.5));

        let stored = PriceRow::new(PriceProvider::Pyth, "x".into(), 200.0, None, 100.0, Some(ts(100)), 10.0, Some(ts(200)), None, None, ts(1000));
        let wire = PriceRow::new(PriceProvider::Pyth, "x".into(), 200.0, None, 150.0, Some(ts(900)), 0.0, None, None, None, ts(1000));
        let updates = stored.merge_extremes(Some(&wire));
        assert_eq!(updates.len(), 1);
        match &updates[0] {
            PriceUpdate::AllTimeHigh { value, date } => {
                assert_eq!(*value, 200.0);
                assert_eq!(*date, Some(ts(1000)));
            }
            _ => panic!("expected AllTimeHigh"),
        }
    }
}
