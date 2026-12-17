use std::collections::{HashMap, HashSet};
use std::time::Duration;

use diesel::dsl::{count, count_star};
use diesel::prelude::*;
use primitives::{AssetId, DateTime, Device, DevicePriceAlert, PriceAlert, PriceAlertNotificationType, PriceAlerts, PriceData};

use crate::models::{DeviceRow, PriceAlertRow};
use crate::repositories::devices_repository::device_row;
use crate::repositories::prices_repository::PricesRepository;
use crate::repositories::{Condition, QueryFilter, matching};
use crate::sql_types::{AssetId as AssetIdRow, DateTimeRow, PriceAlertDirectionRow};
use crate::{DatabaseClient, DatabaseError, DieselResultExt};

#[derive(Debug, Clone)]
pub enum PriceAlertFilter {
    Ids(Vec<i32>),
}

#[derive(Debug, Clone)]
pub enum PriceAlertUpdate {
    LastNotifiedAt(DateTime),
}

impl QueryFilter<crate::schema::price_alerts::table> for PriceAlertFilter {
    fn condition(self) -> Condition<crate::schema::price_alerts::table> {
        use crate::schema::price_alerts::dsl::*;
        match self {
            PriceAlertFilter::Ids(values) => Box::new(id.eq_any(values)),
        }
    }
}

pub trait PriceAlertsRepository {
    fn get_price_alerts(&mut self, after_notified_at: DateTime, max_age: Duration) -> Result<Vec<(i32, PriceAlert, PriceData, Device)>, DatabaseError>;
    fn get_price_alerts_for_device_id(&mut self, device_id: &str, asset_id: Option<&AssetId>) -> Result<Vec<DevicePriceAlert>, DatabaseError>;
    fn get_price_alerts_count_for_device_id(&mut self, device_id: i32) -> Result<i64, DatabaseError>;
    fn get_price_alerts_counts(&mut self) -> Result<Vec<(AssetId, PriceAlertNotificationType, i64)>, DatabaseError>;
    fn get_price_alerts_devices_count(&mut self) -> Result<i64, DatabaseError>;
    fn add_price_alerts(&mut self, device_id: &str, price_alerts: PriceAlerts) -> Result<usize, DatabaseError>;
    fn delete_price_alerts(&mut self, device_id: &str, ids: Vec<String>) -> Result<usize, DatabaseError>;
    fn update_price_alerts(&mut self, filters: Vec<PriceAlertFilter>, updates: Vec<PriceAlertUpdate>) -> Result<usize, DatabaseError>;
}

impl PriceAlertsRepository for DatabaseClient {
    fn get_price_alerts(&mut self, after_notified_at: DateTime, max_age: Duration) -> Result<Vec<(i32, PriceAlert, PriceData, Device)>, DatabaseError> {
        let alerts: Vec<(i32, PriceAlertRow, DeviceRow)> = {
            use crate::schema::devices;
            use crate::schema::price_alerts::dsl::*;

            price_alerts
                .filter((price_direction.is_not_null().and(last_notified_at.is_null())).or(price_direction.is_null().and(last_notified_at.lt(DateTimeRow::from(after_notified_at)).or(last_notified_at.is_null()))))
                .inner_join(devices::table.on(device_id.eq(devices::id)))
                .filter(devices::is_push_enabled.eq(true).and(devices::is_price_alerts_enabled.eq(true)).and(devices::token.ne("")))
                .select((id, PriceAlertRow::as_select(), DeviceRow::as_select()))
                .load(&mut self.connection)?
        };
        if alerts.is_empty() {
            return Ok(vec![]);
        }
        let asset_ids: Vec<AssetId> = alerts.iter().map(|(_, a, _)| a.asset_id.0.clone()).collect::<HashSet<_>>().into_iter().collect();
        let primary: HashMap<String, PriceData> = self.get_primary_prices(&asset_ids, max_age)?.into_iter().map(|(id, price)| (id.to_string(), price)).collect();
        Ok(alerts
            .into_iter()
            .filter_map(|(row_id, alert, device)| primary.get(&alert.asset_id.to_string()).map(|price| (row_id, alert.as_primitive(), price.clone(), device.as_primitive())))
            .collect())
    }

    fn get_price_alerts_for_device_id(&mut self, device_id_value: &str, asset_id_value: Option<&AssetId>) -> Result<Vec<DevicePriceAlert>, DatabaseError> {
        let asset_id_value = asset_id_value.map(ToString::to_string);
        use crate::schema::devices;
        use crate::schema::price_alerts::dsl::*;

        let mut query = price_alerts.inner_join(devices::table.on(device_id.eq(devices::id))).filter(devices::identifier.eq(device_id_value)).into_boxed();

        if let Some(asset_id_value) = asset_id_value {
            query = query.filter(asset_id.eq(asset_id_value));
        }

        let results: Vec<(PriceAlertRow, DeviceRow)> = query.select((PriceAlertRow::as_select(), DeviceRow::as_select())).load(&mut self.connection)?;
        Ok(results
            .into_iter()
            .map(|(alert, device)| DevicePriceAlert {
                device: device.as_primitive(),
                price_alert: alert.as_primitive(),
            })
            .collect())
    }

    fn get_price_alerts_count_for_device_id(&mut self, device_id_value: i32) -> Result<i64, DatabaseError> {
        use crate::schema::price_alerts::dsl::*;
        Ok(price_alerts.filter(device_id.eq(device_id_value)).count().get_result(&mut self.connection)?)
    }

    fn get_price_alerts_counts(&mut self) -> Result<Vec<(AssetId, PriceAlertNotificationType, i64)>, DatabaseError> {
        use crate::schema::price_alerts::dsl::*;
        let rows: Vec<(AssetIdRow, Option<PriceAlertDirectionRow>, Option<f64>, Option<f64>, i64)> = price_alerts
            .group_by((asset_id, price_direction, price, price_percent_change))
            .select((asset_id, price_direction, price, price_percent_change, count_star()))
            .load(&mut self.connection)?;
        Ok(rows
            .into_iter()
            .map(|(asset, direction, target, percent_change, count)| (asset.0, PriceAlertNotificationType::new(direction.as_deref(), target, percent_change), count))
            .collect())
    }

    fn get_price_alerts_devices_count(&mut self) -> Result<i64, DatabaseError> {
        use crate::schema::price_alerts::dsl::*;
        Ok(price_alerts.select(count(device_id).aggregate_distinct()).get_result(&mut self.connection)?)
    }

    fn add_price_alerts(&mut self, device_id_value: &str, values: PriceAlerts) -> Result<usize, DatabaseError> {
        let device = device_row(self, device_id_value).or_not_found(device_id_value.to_string())?;
        let rows = values.into_iter().map(|x| PriceAlertRow::new_price_alert(x, device.id)).collect::<Vec<_>>();
        use crate::schema::price_alerts::dsl::*;
        Ok(diesel::insert_into(price_alerts)
            .values(rows)
            .on_conflict((device_id, identifier))
            .do_update()
            .set(last_notified_at.eq(Option::<DateTimeRow>::None))
            .execute(&mut self.connection)?)
    }

    fn delete_price_alerts(&mut self, device_id_value: &str, ids: Vec<String>) -> Result<usize, DatabaseError> {
        let device = device_row(self, device_id_value).or_not_found(device_id_value.to_string())?;
        use crate::schema::price_alerts::dsl::*;
        Ok(diesel::delete(price_alerts.filter(device_id.eq(device.id).and(identifier.eq_any(ids)))).execute(&mut self.connection)?)
    }

    fn update_price_alerts(&mut self, filters: Vec<PriceAlertFilter>, updates: Vec<PriceAlertUpdate>) -> Result<usize, DatabaseError> {
        use crate::schema::price_alerts::dsl::*;
        Ok(updates.into_iter().try_fold(0, |total, update| {
            let target = price_alerts.filter(matching(filters.clone()));
            let updated = match update {
                PriceAlertUpdate::LastNotifiedAt(value) => diesel::update(target).set(last_notified_at.eq(DateTimeRow::from(value))).execute(&mut self.connection)?,
            };
            Ok::<_, diesel::result::Error>(total + updated)
        })?)
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use std::collections::HashMap;

    use primitives::{Asset, AssetId, AssetType, Chain, Currency, Device, FiatRate, FiatRateProvider, PriceAlert, PriceAlertDirection, PriceAlertNotificationType};

    use crate::{AssetsRepository, ChainsRepository, Database, DatabaseError, DevicesRepository, FiatRepository, PriceAlertsRepository};

    #[tokio::test]
    async fn test_get_price_alerts_counts_groups_by_notification_type() {
        let asset_id = AssetId::from_token(Chain::Ethereum, "0xpricealertstest");
        let added = asset_id.clone();
        let (devices_before, counts, devices_after) = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::new(added.clone(), "Price Alerts Test".to_string(), "PAT".to_string(), 18, AssetType::ERC20).as_basic_primitive()])?;
                client.set_fiat_rates(FiatRateProvider::Coingecko, vec![FiatRate { symbol: Currency::USD, rate: 1.0 }])?;
                let devices_before = client.get_price_alerts_devices_count()?;
                client.add_device(Device {
                    id: "price-alerts-first".to_string(),
                    ..Device::mock()
                })?;
                client.add_device(Device {
                    id: "price-alerts-second".to_string(),
                    ..Device::mock()
                })?;
                client.add_price_alerts(
                    "price-alerts-first",
                    vec![
                        PriceAlert::new_auto(added.clone(), Currency::USD),
                        PriceAlert::new_price(added.clone(), Currency::USD, 100.0, PriceAlertDirection::Up),
                        PriceAlert::new_price(added.clone(), Currency::USD, 200.0, PriceAlertDirection::Up),
                        PriceAlert::new_price_percent(added.clone(), Currency::USD, 5.0, PriceAlertDirection::Down),
                    ],
                )?;
                client.add_price_alerts("price-alerts-second", vec![PriceAlert::new_auto(added.clone(), Currency::USD)])?;
                Ok((devices_before, client.get_price_alerts_counts()?, client.get_price_alerts_devices_count()?))
            })
            .await
            .unwrap();

        let mut by_type = HashMap::new();
        for (_, notification_type, count) in counts.into_iter().filter(|(id, _, _)| *id == asset_id) {
            *by_type.entry(notification_type).or_default() += count;
        }

        assert_eq!(
            by_type,
            HashMap::from([(PriceAlertNotificationType::Auto, 2), (PriceAlertNotificationType::Price, 2), (PriceAlertNotificationType::PricePercentChange, 1)])
        );
        assert_eq!(devices_after - devices_before, 2);
    }
}
