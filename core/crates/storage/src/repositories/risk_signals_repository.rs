use std::time::Duration;

use diesel::prelude::*;
use primitives::rewards::RewardStatus as PrimitiveRewardStatus;
use primitives::{DateTime, NewRiskSignal, Platform as PrimitivePlatform, RiskSignal};

use crate::models::{NewRiskSignalRow, RiskSignalRow};
use crate::repositories::rewards_repository::require_rewards;
use crate::repositories::{Condition, QueryFilter, in_key_order, matching};
use crate::schema::{rewards, rewards_referral_attempts, rewards_referrals, rewards_risk_signals};
use crate::sql_types::{DateTimeRow, Platform, RewardStatus};
use crate::{DatabaseClient, DatabaseError, RewardsRepository};

#[derive(Debug, Clone, Default)]
pub struct AbusePatterns {
    pub max_countries_per_device: i64,
    pub max_referrers_per_device: i64,
    pub max_referrers_per_fingerprint: i64,
    pub max_devices_per_ip: i64,
    pub signals_in_velocity_window: i64,
}

pub struct AbuseFacts {
    pub username: String,
    pub status: PrimitiveRewardStatus,
    pub referral_count: i64,
    pub attempt_count: i64,
    pub risk_score_sum: i64,
    pub patterns: AbusePatterns,
    pub referrer_disabled: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum RiskSignalField {
    Country,
    Device,
    Referrer,
}

#[derive(Debug, Clone)]
pub enum RiskSignalFilter {
    CreatedAfter(DateTime),
    Device(i32),
    DeviceModel(String, PrimitivePlatform, String),
    Fingerprint(String),
    IpAddress(String),
    Referrer(String),
    ReferrerStatus(PrimitiveRewardStatus),
}

impl QueryFilter<rewards_risk_signals::table> for RiskSignalFilter {
    fn condition(self) -> Condition<rewards_risk_signals::table> {
        use crate::schema::rewards_risk_signals::dsl::*;
        match self {
            RiskSignalFilter::CreatedAfter(since) => Box::new(created_at.ge(DateTimeRow::from(since))),
            RiskSignalFilter::Device(value) => Box::new(device_id.eq(value)),
            RiskSignalFilter::DeviceModel(model, platform, locale) => Box::new(device_model.eq(model).and(device_platform.eq(Platform::from(platform))).and(device_locale.eq(locale))),
            RiskSignalFilter::Fingerprint(value) => Box::new(fingerprint.eq(value)),
            RiskSignalFilter::IpAddress(value) => Box::new(ip_address.eq(value)),
            RiskSignalFilter::Referrer(value) => Box::new(referrer_username.eq(value)),
            RiskSignalFilter::ReferrerStatus(value) => Box::new(referrer_username.eq_any(rewards::table.filter(rewards::status.eq(RewardStatus::from(value))).select(rewards::username))),
        }
    }
}

pub trait RiskSignalsRepository {
    fn add_risk_signal(&mut self, signal: NewRiskSignal) -> Result<i32, DatabaseError>;
    fn get_fingerprint_exists_for_referrer(&mut self, fingerprint: &str, referrer_username: &str, since: DateTime) -> Result<bool, DatabaseError>;
    fn get_matching_risk_signals(&mut self, fingerprint: &str, ip_address: &str, ip_isp: &str, device_model: &str, device_id: i32, since: DateTime, limit: i64) -> Result<Vec<RiskSignal>, DatabaseError>;
    fn get_referrer_usernames_with_referrals(&mut self, since: DateTime, min_referrals: i64) -> Result<Vec<String>, DatabaseError>;
    fn get_risk_signals_count(&mut self, distinct: RiskSignalField, filters: Vec<RiskSignalFilter>) -> Result<i64, DatabaseError>;
    fn get_abuse_facts(&mut self, username: &str, since: DateTime, velocity_window: Duration) -> Result<AbuseFacts, DatabaseError>;
}

impl RiskSignalsRepository for DatabaseClient {
    fn get_abuse_facts(&mut self, username: &str, since: DateTime, velocity_window: Duration) -> Result<AbuseFacts, DatabaseError> {
        let status = *require_rewards(self, username)?.status;
        let referral_count = self.get_referrals_count_since(username, since)?;
        let attempt_count = rewards_referral_attempts::table
            .filter(rewards_referral_attempts::referrer_username.eq(username))
            .filter(rewards_referral_attempts::created_at.ge(DateTimeRow::from(since)))
            .filter(rewards_referral_attempts::risk_signal_id.is_not_null())
            .count()
            .get_result(&mut self.connection)?;
        let signals = rewards_risk_signals::table
            .filter(matching(vec![RiskSignalFilter::Referrer(username.to_string()), RiskSignalFilter::CreatedAfter(since)]))
            .select(RiskSignalRow::as_select())
            .load(&mut self.connection)?;
        let patterns = abuse_patterns(self, &signals, since, velocity_window)?;
        let referrer_disabled = self
            .get_referrer_username(username)
            .ok()
            .flatten()
            .and_then(|referrer| require_rewards(self, &referrer).ok())
            .is_some_and(|rewards| *rewards.status == PrimitiveRewardStatus::Disabled);
        Ok(AbuseFacts {
            username: username.to_string(),
            status,
            referral_count,
            attempt_count,
            risk_score_sum: signals.iter().map(|signal| i64::from(signal.risk_score)).sum(),
            patterns,
            referrer_disabled,
        })
    }

    fn add_risk_signal(&mut self, signal: NewRiskSignal) -> Result<i32, DatabaseError> {
        use crate::schema::rewards_risk_signals::dsl;
        let signal = NewRiskSignalRow {
            fingerprint: signal.fingerprint,
            referrer_username: signal.referrer_username,
            device_id: signal.device_id,
            device_platform: signal.device_platform.into(),
            device_platform_store: signal.device_platform_store.into(),
            device_os: signal.device_os,
            device_model: signal.device_model,
            device_locale: signal.device_locale,
            device_currency: signal.device_currency,
            ip_address: signal.ip_address,
            ip_country_code: signal.ip_country_code,
            ip_usage_type: signal.ip_usage_type.into(),
            ip_isp: signal.ip_isp,
            ip_abuse_score: signal.ip_abuse_score,
            risk_score: signal.risk_score,
            user_agent: signal.user_agent,
            metadata: Some(signal.metadata),
        };
        Ok(diesel::insert_into(dsl::rewards_risk_signals).values(&signal).returning(dsl::id).get_result(&mut self.connection)?)
    }

    fn get_fingerprint_exists_for_referrer(&mut self, fingerprint: &str, referrer_username: &str, since: DateTime) -> Result<bool, DatabaseError> {
        let filters = vec![
            RiskSignalFilter::Fingerprint(fingerprint.to_string()),
            RiskSignalFilter::Referrer(referrer_username.to_string()),
            RiskSignalFilter::CreatedAfter(since),
        ];
        Ok(diesel::select(diesel::dsl::exists(rewards_risk_signals::table.filter(matching(filters)))).get_result(&mut self.connection)?)
    }

    fn get_matching_risk_signals(&mut self, fingerprint: &str, ip_address: &str, ip_isp: &str, device_model: &str, device_id: i32, since: DateTime, limit: i64) -> Result<Vec<RiskSignal>, DatabaseError> {
        use crate::schema::rewards_risk_signals::dsl;

        let rows = dsl::rewards_risk_signals
            .filter(dsl::created_at.ge(DateTimeRow::from(since)))
            .filter(
                dsl::fingerprint
                    .eq(fingerprint)
                    .or(dsl::ip_address.eq(ip_address))
                    .or(dsl::ip_isp.eq(ip_isp).and(dsl::device_model.eq(device_model)))
                    .or(dsl::device_id.eq(device_id)),
            )
            .order(dsl::created_at.desc())
            .limit(limit)
            .select(RiskSignalRow::as_select())
            .load(&mut self.connection)?;
        Ok(rows
            .into_iter()
            .map(|row| RiskSignal {
                fingerprint: row.fingerprint,
                referrer_username: row.referrer_username,
                device_id: row.device_id,
                device_platform: row.device_platform.0,
                device_model: row.device_model,
                ip_address: row.ip_address,
                ip_isp: row.ip_isp,
                created_at: row.created_at.into(),
            })
            .collect())
    }

    fn get_referrer_usernames_with_referrals(&mut self, since: DateTime, min_referrals: i64) -> Result<Vec<String>, DatabaseError> {
        use diesel::dsl::count_star;

        Ok(rewards_referrals::table
            .inner_join(rewards::table.on(rewards_referrals::referrer_username.eq(rewards::username)))
            .filter(rewards::status.ne(RewardStatus::Attribution))
            .filter(rewards::status.ne(RewardStatus::Disabled))
            .filter(rewards_referrals::created_at.ge(DateTimeRow::from(since)))
            .group_by(rewards_referrals::referrer_username)
            .having(count_star().ge(min_referrals))
            .select(rewards_referrals::referrer_username)
            .load(&mut self.connection)?)
    }

    fn get_risk_signals_count(&mut self, distinct: RiskSignalField, filters: Vec<RiskSignalFilter>) -> Result<i64, DatabaseError> {
        use crate::schema::rewards_risk_signals::dsl::*;
        use diesel::dsl::count;

        let signals = rewards_risk_signals.filter(matching(filters));
        Ok(match distinct {
            RiskSignalField::Country => signals.select(count(ip_country_code).aggregate_distinct()).first(&mut self.connection)?,
            RiskSignalField::Device => signals.select(count(device_id).aggregate_distinct()).first(&mut self.connection)?,
            RiskSignalField::Referrer => signals.select(count(referrer_username).aggregate_distinct()).first(&mut self.connection)?,
        })
    }
}

fn abuse_patterns(client: &mut DatabaseClient, signals: &[RiskSignalRow], since: DateTime, velocity_window: Duration) -> Result<AbusePatterns, DatabaseError> {
    use crate::schema::rewards_risk_signals::dsl::*;
    use diesel::dsl::count;

    let is_recent = created_at.ge(DateTimeRow::from(since));
    let devices = rewards_risk_signals
        .filter(device_id.eq_any(signals.iter().map(|signal| signal.device_id).collect::<Vec<_>>()).and(is_recent))
        .group_by(device_id)
        .select((count(ip_country_code).aggregate_distinct(), count(referrer_username).aggregate_distinct()))
        .load::<(i64, i64)>(&mut client.connection)?;
    let referrers_by_fingerprint = rewards_risk_signals
        .filter(fingerprint.eq_any(signals.iter().map(|signal| &signal.fingerprint).collect::<Vec<_>>()).and(is_recent))
        .group_by(fingerprint)
        .select(count(referrer_username).aggregate_distinct())
        .load::<i64>(&mut client.connection)?;
    let devices_by_ip = rewards_risk_signals
        .filter(ip_address.eq_any(signals.iter().map(|signal| &signal.ip_address).collect::<Vec<_>>()).and(is_recent))
        .group_by(ip_address)
        .select(count(device_id).aggregate_distinct())
        .load::<i64>(&mut client.connection)?;

    Ok(AbusePatterns {
        max_countries_per_device: devices.iter().map(|(countries, _)| *countries).max().unwrap_or_default(),
        max_referrers_per_device: devices.iter().map(|(_, referrers)| *referrers).max().unwrap_or_default(),
        max_referrers_per_fingerprint: referrers_by_fingerprint.into_iter().max().unwrap_or_default(),
        max_devices_per_ip: devices_by_ip.into_iter().max().unwrap_or_default(),
        signals_in_velocity_window: max_signals_in_window(signals.iter().map(|signal| *signal.created_at).collect(), velocity_window),
    })
}

fn max_signals_in_window(created_at: Vec<DateTime>, window: Duration) -> i64 {
    let created_at = in_key_order(created_at, |value| *value);
    let signals_until = |(index, last): (usize, &DateTime)| index + 1 - created_at.partition_point(|value| *last - *value > window);
    created_at.iter().enumerate().map(signals_until).max().unwrap_or_default() as i64
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use diesel::prelude::*;
    use primitives::rewards::RewardStatus;
    use primitives::{DAY, DateTime, HOUR, IpUsageType, NewRiskSignal, Platform, PlatformStore};
    use serde_json::json;

    use crate::sql_types::DateTimeRow;
    use crate::testkit::rewards_user_mock::RewardsUser;
    use crate::{Database, DatabaseClient, DatabaseError, RewardsRepository, RiskSignalField, RiskSignalFilter, RiskSignalsRepository};

    fn add_signal(client: &mut DatabaseClient, referrer: &RewardsUser, device: &RewardsUser, fingerprint: &str, ip_address: &str, country: &str, created_at: DateTime) -> Result<(), DatabaseError> {
        use crate::schema::rewards_risk_signals::dsl;
        let signal_id = client.add_risk_signal(NewRiskSignal {
            fingerprint: fingerprint.to_string(),
            referrer_username: referrer.username.clone(),
            device_id: device.device_id,
            device_platform: Platform::IOS,
            device_platform_store: PlatformStore::AppStore,
            device_os: "iOS".to_string(),
            device_model: "iPhone".to_string(),
            device_locale: "en".to_string(),
            device_currency: "USD".to_string(),
            ip_address: ip_address.to_string(),
            ip_country_code: country.to_string(),
            ip_usage_type: IpUsageType::Isp,
            ip_isp: "ISP".to_string(),
            ip_abuse_score: 0,
            risk_score: 10,
            user_agent: "agent".to_string(),
            metadata: json!({}),
        })?;
        diesel::update(dsl::rewards_risk_signals.find(signal_id))
            .set(dsl::created_at.eq(DateTimeRow::from(created_at)))
            .execute(&mut client.connection)?;
        Ok(())
    }

    #[tokio::test]
    async fn test_abuse_facts() {
        let now = DateTime::now();
        let since = now - DAY * 7;
        let (facts, counts) = Database::mock()
            .run(move |client| {
                let referrer = RewardsUser::mock(client, "referrer")?;
                let other = RewardsUser::mock(client, "other")?;
                let third = RewardsUser::mock(client, "third")?;
                [
                    (&referrer, &referrer, "fingerprint-1", "ip-1", "US", now),
                    (&referrer, &referrer, "fingerprint-2", "ip-2", "DE", now - HOUR / 2),
                    (&referrer, &other, "fingerprint-1", "ip-1", "US", now - DAY),
                    (&referrer, &third, "fingerprint-3", "ip-3", "CA", now - DAY * 30),
                    (&other, &referrer, "fingerprint-1", "ip-4", "FR", now),
                    (&other, &referrer, "fingerprint-4", "ip-4", "ES", now),
                    (&other, &third, "fingerprint-4", "ip-1", "IT", now),
                ]
                .into_iter()
                .try_for_each(|(user, device, fingerprint, ip_address, country, created_at)| add_signal(client, user, device, fingerprint, ip_address, country, created_at))?;
                client.set_rewards_disabled(&other.username, "abuse", "")?;
                client.add_referral(&other.username, &referrer.username, referrer.device_id, None, Some(now), &RewardStatus::Attribution)?;

                let device_model = |platform| RiskSignalFilter::DeviceModel("iPhone".to_string(), platform, "en".to_string());
                let counts = [
                    (RiskSignalField::Referrer, vec![RiskSignalFilter::Device(third.device_id), RiskSignalFilter::ReferrerStatus(RewardStatus::Disabled)]),
                    (RiskSignalField::Referrer, vec![RiskSignalFilter::IpAddress("ip-2".to_string()), RiskSignalFilter::ReferrerStatus(RewardStatus::Disabled)]),
                    (RiskSignalField::Referrer, vec![RiskSignalFilter::Fingerprint("fingerprint-1".to_string())]),
                    (RiskSignalField::Referrer, vec![device_model(Platform::IOS)]),
                    (RiskSignalField::Referrer, vec![device_model(Platform::Android)]),
                    (RiskSignalField::Country, vec![RiskSignalFilter::Referrer(referrer.username.clone())]),
                    (RiskSignalField::Device, vec![RiskSignalFilter::Referrer(referrer.username.clone())]),
                ]
                .into_iter()
                .map(|(distinct, filters)| client.get_risk_signals_count(distinct, [filters, vec![RiskSignalFilter::CreatedAfter(since)]].concat()))
                .collect::<Result<Vec<_>, _>>()?;
                Ok::<_, DatabaseError>((client.get_abuse_facts(&referrer.username, since, HOUR)?, counts))
            })
            .await
            .unwrap();

        assert_eq!(counts, [1, 0, 2, 2, 0, 2, 2]);
        assert_eq!(facts.risk_score_sum, 30);
        assert!(facts.referrer_disabled);
        assert_eq!(facts.patterns.max_countries_per_device, 4);
        assert_eq!(facts.patterns.max_referrers_per_device, 2);
        assert_eq!(facts.patterns.max_referrers_per_fingerprint, 2);
        assert_eq!(facts.patterns.max_devices_per_ip, 3);
        assert_eq!(facts.patterns.signals_in_velocity_window, 2);
    }
}
