use diesel::prelude::*;
use diesel::result::Error as DieselError;
use diesel::sql_types::Text;
use primitives::rewards::RewardStatus as PrimitiveRewardStatus;
use primitives::{Chain, DAY, DateTime, ReferralLeader, ReferralLeaderboard, RewardEvent};

use crate::models::{NewRewardEventRow, NewRewardReferralRow, NewRewardsRow, NewUsernameRow, ReferralAttemptRow, RewardEventRow, RewardReferralRow, RewardsRow, UsernameRow};
use crate::repositories::transactions_repository::confirmed_transactions_count_since;
use crate::repositories::wallets_repository::{device_multicoin_wallet_ids, first_subscription_dates, last_activity_date, wallet_row_by_id};
use crate::repositories::{Condition, QueryFilter, matching};
use crate::sql_types::{DateTimeRow, RewardEventType, RewardStatus, UsernameStatus};
use crate::{DatabaseClient, DatabaseError, DieselResultExt};

#[derive(Debug, Clone)]
pub enum RewardsFilter {
    Statuses(Vec<PrimitiveRewardStatus>),
}

impl QueryFilter<crate::schema::rewards::table> for RewardsFilter {
    fn condition(self) -> Condition<crate::schema::rewards::table> {
        use crate::schema::rewards::dsl::*;
        match self {
            RewardsFilter::Statuses(values) => Box::new(status.eq_any(values.into_iter().map(RewardStatus::from).collect::<Vec<_>>())),
        }
    }
}

const LEADERBOARD_LIMIT: i64 = 10;

diesel::define_sql_function!(fn lower(x: Text) -> Text);

pub enum UsernameLookup<'a> {
    Username(&'a str),
    WalletId(i32),
}

fn add_referral(client: &mut DatabaseClient, referral: NewRewardReferralRow) -> Result<(), DieselError> {
    use crate::schema::{rewards, rewards_referrals};
    use diesel::Connection;

    client.connection.transaction(|conn| {
        diesel::insert_into(rewards_referrals::table).values(&referral).execute(conn)?;

        diesel::update(rewards::table.filter(rewards::username.eq(&referral.referred_username)))
            .set(rewards::referrer_username.eq(&referral.referrer_username))
            .execute(conn)?;

        diesel::update(rewards::table.filter(rewards::username.eq(&referral.referrer_username)))
            .set(rewards::referral_count.eq(rewards::referral_count + 1))
            .execute(conn)?;

        Ok(())
    })
}

fn get_referral_by_referred_device_id(client: &mut DatabaseClient, referred_device_id: i32) -> Result<Option<RewardReferralRow>, DieselError> {
    use crate::schema::rewards_referrals::dsl;
    dsl::rewards_referrals
        .filter(dsl::referred_device_id.eq(referred_device_id))
        .select(RewardReferralRow::as_select())
        .first(&mut client.connection)
        .optional()
}

fn get_referral_by_username(client: &mut DatabaseClient, username: &str) -> Result<Option<RewardReferralRow>, DieselError> {
    use crate::schema::rewards_referrals::dsl;
    dsl::rewards_referrals
        .filter(dsl::referred_username.eq(username))
        .select(RewardReferralRow::as_select())
        .first(&mut client.connection)
        .optional()
}

fn set_referral_verified(client: &mut DatabaseClient, referral_id: i32, referrer_username: &str, referrer_status: &PrimitiveRewardStatus, referred_username: &str) -> Result<Vec<RewardEventRow>, DatabaseError> {
    use crate::schema::rewards_referrals::dsl;
    let updated = diesel::update(dsl::rewards_referrals.find(referral_id).filter(dsl::verified_at.is_null()))
        .set(dsl::verified_at.eq(DateTimeRow::from(DateTime::now())))
        .execute(&mut client.connection)?;
    if updated == 0 {
        return Ok(vec![]);
    }
    add_referral_verified_events(client, referrer_username, referrer_status, referred_username)
}

fn get_username(client: &mut DatabaseClient, lookup: UsernameLookup) -> Result<UsernameRow, diesel::result::Error> {
    use crate::schema::usernames::dsl;
    match lookup {
        UsernameLookup::Username(username) => dsl::usernames.filter(lower(dsl::username).eq(username.to_lowercase())).select(UsernameRow::as_select()).first(&mut client.connection),
        UsernameLookup::WalletId(wallet_id) => dsl::usernames.filter(dsl::wallet_id.eq(wallet_id)).select(UsernameRow::as_select()).first(&mut client.connection),
    }
}

fn set_rewards_verification(client: &mut DatabaseClient, username: &str, status: RewardStatus, verify_after: Option<DateTime>) -> Result<(), DatabaseError> {
    use crate::schema::rewards::dsl;
    diesel::update(dsl::rewards.filter(dsl::username.eq(username)))
        .set((dsl::status.eq(status), dsl::verify_after.eq(verify_after.map(DateTimeRow::from))))
        .execute(&mut client.connection)?;
    Ok(())
}

fn add_event(client: &mut DatabaseClient, username: &str, event_type: RewardEventType) -> Result<RewardEventRow, DieselError> {
    use crate::schema::{rewards, rewards_events};
    use diesel::Connection;

    let points = event_type.points();
    client.connection.transaction(|conn| {
        let event = diesel::insert_into(rewards_events::table)
            .values(NewRewardEventRow { username: username.to_string(), event_type })
            .returning(RewardEventRow::as_returning())
            .get_result(conn)?;

        diesel::update(rewards::table.filter(rewards::username.eq(username)))
            .set(rewards::points.eq(rewards::points + points))
            .returning(rewards::username)
            .get_result::<String>(conn)?;

        Ok(event)
    })
}

fn get_top_referrers_since(client: &mut DatabaseClient, event_types: &[RewardEventType], since: DateTime, limit: i64) -> Result<Vec<(String, i64)>, DieselError> {
    use crate::schema::{rewards, rewards_events};
    use diesel::dsl::count_star;

    rewards_events::table
        .inner_join(rewards::table.on(rewards_events::username.eq(rewards::username)))
        .filter(rewards::status.ne(RewardStatus::Attribution))
        .filter(rewards::status.ne(RewardStatus::Disabled))
        .filter(rewards_events::event_type.eq_any(event_types))
        .filter(rewards_events::created_at.ge(DateTimeRow::from(since)))
        .group_by(rewards_events::username)
        .select((rewards_events::username, count_star()))
        .order_by(count_star().desc())
        .limit(limit)
        .load(&mut client.connection)
}

fn find_username(client: &mut DatabaseClient, lookup: UsernameLookup<'_>) -> Result<Option<UsernameRow>, DieselError> {
    get_username(client, lookup).optional()
}

fn require_username(client: &mut DatabaseClient, lookup: UsernameLookup<'_>) -> Result<UsernameRow, DatabaseError> {
    match lookup {
        UsernameLookup::Username(username) => get_username(client, lookup).or_not_found(username.to_string()),
        UsernameLookup::WalletId(wallet_id) => get_username(client, lookup).or_not_found_internal(wallet_id.to_string()),
    }
}

pub(crate) fn require_rewards(client: &mut DatabaseClient, username: &str) -> Result<RewardsRow, DatabaseError> {
    use crate::schema::rewards::dsl;
    dsl::rewards
        .find(username)
        .select(RewardsRow::as_select())
        .first(&mut client.connection)
        .optional()?
        .ok_or_else(|| DatabaseError::not_found("Rewards", username.to_string()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RewardsEligibilityConfig {
    pub activity_cutoff: DateTime,
    pub transactions_required: i64,
}

#[derive(Debug, Clone)]
pub struct ReferrerInfo {
    pub status: PrimitiveRewardStatus,
    pub referral_count: i32,
    pub wallet_id: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReferralRecord {
    pub id: i32,
    pub referrer_username: String,
    pub referred_username: String,
    pub referred_device_id: i32,
    pub verified_at: Option<DateTime>,
}

impl From<RewardReferralRow> for ReferralRecord {
    fn from(row: RewardReferralRow) -> Self {
        Self {
            id: row.id,
            referrer_username: row.referrer_username,
            referred_username: row.referred_username,
            referred_device_id: row.referred_device_id,
            verified_at: row.verified_at.map(Into::into),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RewardsVerification {
    pub status: PrimitiveRewardStatus,
    pub verify_after: Option<DateTime>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReferralUseFactsRecord {
    pub referred_username: String,
    pub referred_status: Option<PrimitiveRewardStatus>,
    pub wallet_first_subscription_at: Option<DateTime>,
    pub device_wallets: Vec<(i32, Option<DateTime>)>,
    pub device_referral: Option<ReferralRecord>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RewardIdentityRecord {
    pub username: String,
    pub wallet_address: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RewardsRecord {
    pub status: PrimitiveRewardStatus,
    pub points: i32,
    pub referral_count: i32,
    pub referrer_username: Option<String>,
    pub disable_reason: Option<String>,
    pub verify_after: Option<DateTime>,
    pub created_at: DateTime,
}

impl From<RewardsRow> for RewardsRecord {
    fn from(row: RewardsRow) -> Self {
        Self {
            status: *row.status,
            points: row.points,
            referral_count: row.referral_count,
            referrer_username: row.referrer_username,
            disable_reason: row.disable_reason,
            verify_after: row.verify_after.map(Into::into),
            created_at: row.created_at.into(),
        }
    }
}

fn add_referral_verified_events(client: &mut DatabaseClient, referrer_username: &str, referrer_status: &PrimitiveRewardStatus, referred_username: &str) -> Result<Vec<RewardEventRow>, DatabaseError> {
    let referrer_event = (*referrer_status != PrimitiveRewardStatus::Attribution).then_some((referrer_username, RewardEventType::InviteNew));
    let events = referrer_event.into_iter().chain([(referred_username, RewardEventType::Joined)]);
    Ok(events.map(|(username, event_type)| add_event(client, username, event_type)).collect::<Result<Vec<_>, _>>()?)
}

fn reward_events(rows: Vec<RewardEventRow>) -> Vec<RewardEvent> {
    rows.iter().map(RewardEventRow::as_primitive).collect()
}

pub trait RewardsRepository {
    fn get_rewards_record(&mut self, username: &str) -> Result<RewardsRecord, DatabaseError>;
    fn get_reward_event(&mut self, event_id: i32) -> Result<RewardEvent, DatabaseError>;
    fn get_reward_identity(&mut self, wallet_id: i32) -> Result<RewardIdentityRecord, DatabaseError>;
    fn get_or_add_reward_identity(&mut self, wallet_id: i32, device_id: i32) -> Result<RewardIdentityRecord, DatabaseError>;
    fn set_username(&mut self, wallet_id: i32, username: &str) -> Result<i32, DatabaseError>;
    fn get_referral_code(&mut self, code: &str) -> Result<Option<String>, DatabaseError>;
    fn get_referrer_info(&mut self, username: &str) -> Result<ReferrerInfo, DatabaseError>;
    fn get_rewards_verification(&mut self, username: &str) -> Result<RewardsVerification, DatabaseError>;
    fn get_referral_use_facts(&mut self, wallet_id: i32, device_id: i32) -> Result<ReferralUseFactsRecord, DatabaseError>;
    fn get_referral_by_referred_username(&mut self, username: &str) -> Result<Option<ReferralRecord>, DatabaseError>;
    fn delete_rewards_verification_delay(&mut self, username: &str) -> Result<(), DatabaseError>;
    fn set_rewards_verification_delay(&mut self, username: &str, verify_after: DateTime) -> Result<(), DatabaseError>;
    fn update_referral_verified(&mut self, referral_id: i32, referrer_username: &str, referrer_status: &PrimitiveRewardStatus, referred_username: &str) -> Result<Vec<RewardEvent>, DatabaseError>;
    fn add_referral(
        &mut self,
        referrer_username: &str,
        referred_username: &str,
        device_id: i32,
        risk_signal_id: Option<i32>,
        verified_at: Option<DateTime>,
        referrer_status: &PrimitiveRewardStatus,
    ) -> Result<Vec<RewardEvent>, DatabaseError>;
    fn add_referral_attempt(&mut self, referrer_username: &str, referred_wallet_id: i32, device_id: i32, risk_signal_id: Option<i32>, reason: &str) -> Result<(), DatabaseError>;
    fn get_wallet_id_by_username(&mut self, username: &str) -> Result<i32, DatabaseError>;
    fn get_referrer_username(&mut self, referred_username: &str) -> Result<Option<String>, DatabaseError>;
    fn get_address_by_username(&mut self, username: &str) -> Result<String, DatabaseError>;
    fn get_referrals_count_since(&mut self, referrer_username: &str, since: DateTime) -> Result<i64, DatabaseError>;
    fn get_rewards_leaderboard(&mut self) -> Result<ReferralLeaderboard, DatabaseError>;
    fn set_rewards_disabled(&mut self, username: &str, reason: &str, comment: &str) -> Result<i32, DatabaseError>;
    fn get_usernames_by_filter(&mut self, filters: Vec<RewardsFilter>) -> Result<Vec<String>, DatabaseError>;
    fn get_eligible_wallet_id(&mut self, username: &str, eligibility: RewardsEligibilityConfig) -> Result<Option<i32>, DatabaseError>;
    fn update_rewards_verified(&mut self, username: &str) -> Result<Vec<i32>, DatabaseError>;
}

impl RewardsRepository for DatabaseClient {
    fn get_rewards_record(&mut self, username: &str) -> Result<RewardsRecord, DatabaseError> {
        Ok(require_rewards(self, username)?.into())
    }

    fn get_reward_event(&mut self, event_id: i32) -> Result<RewardEvent, DatabaseError> {
        use crate::schema::rewards_events::dsl;
        let event = dsl::rewards_events.find(event_id).select(RewardEventRow::as_select()).first(&mut self.connection).or_not_found_internal(event_id.to_string())?;
        Ok(event.as_primitive())
    }

    fn get_reward_identity(&mut self, wallet_id: i32) -> Result<RewardIdentityRecord, DatabaseError> {
        let username = require_username(self, UsernameLookup::WalletId(wallet_id))?.username;
        let wallet_address = wallet_row_by_id(self, wallet_id)?.wallet_id.address().to_string();
        Ok(RewardIdentityRecord { username, wallet_address })
    }

    fn get_or_add_reward_identity(&mut self, wallet_id: i32, device_id: i32) -> Result<RewardIdentityRecord, DatabaseError> {
        let wallet_address = wallet_row_by_id(self, wallet_id)?.wallet_id.address().to_string();
        let username = match find_username(self, UsernameLookup::WalletId(wallet_id))? {
            Some(username) => username.username,
            None => {
                diesel::insert_into(crate::schema::usernames::table)
                    .values(NewUsernameRow {
                        username: wallet_address.clone(),
                        wallet_id,
                        status: UsernameStatus::Unverified,
                    })
                    .execute(&mut self.connection)?;
                wallet_address.clone()
            }
        };
        diesel::insert_into(crate::schema::rewards::table)
            .values(NewRewardsRow::new(username.clone(), device_id))
            .on_conflict_do_nothing()
            .execute(&mut self.connection)?;
        Ok(RewardIdentityRecord { username, wallet_address })
    }

    fn set_username(&mut self, wallet_id: i32, username: &str) -> Result<i32, DatabaseError> {
        use crate::schema::usernames::dsl;
        diesel::update(dsl::usernames.filter(dsl::wallet_id.eq(wallet_id)))
            .set(dsl::username.eq(username))
            .returning(UsernameRow::as_returning())
            .get_result(&mut self.connection)
            .or_not_found_internal(wallet_id.to_string())?;
        Ok(add_event(self, username, RewardEventType::CreateUsername)?.id)
    }

    fn get_referral_code(&mut self, code: &str) -> Result<Option<String>, DatabaseError> {
        Ok(find_username(self, UsernameLookup::Username(code))?.map(|username| username.username))
    }

    fn get_referrer_info(&mut self, username: &str) -> Result<ReferrerInfo, DatabaseError> {
        let username_row = require_username(self, UsernameLookup::Username(username))?;
        let rewards = require_rewards(self, username)?;
        Ok(ReferrerInfo {
            status: *rewards.status,
            referral_count: rewards.referral_count,
            wallet_id: username_row.wallet_id,
        })
    }

    fn get_rewards_verification(&mut self, username: &str) -> Result<RewardsVerification, DatabaseError> {
        let rewards = require_rewards(self, username)?;
        Ok(RewardsVerification {
            status: *rewards.status,
            verify_after: rewards.verify_after.map(Into::into),
        })
    }

    fn get_referral_use_facts(&mut self, wallet_id: i32, device_id: i32) -> Result<ReferralUseFactsRecord, DatabaseError> {
        let referred_username = match find_username(self, UsernameLookup::WalletId(wallet_id))? {
            Some(username) => username.username,
            None => wallet_row_by_id(self, wallet_id)?.wallet_id.address().to_string(),
        };
        let referred_status = self.get_rewards_verification(&referred_username).ok().map(|verification| verification.status);
        let device_wallet_ids = device_multicoin_wallet_ids(self, device_id, Chain::Ethereum)?;
        let first_subscriptions = first_subscription_dates(self, [device_wallet_ids.clone(), vec![wallet_id]].concat())?;
        let wallet_first_subscription_at = first_subscriptions.get(&wallet_id).copied();
        let device_wallets = device_wallet_ids.into_iter().map(|wallet_id| (wallet_id, first_subscriptions.get(&wallet_id).copied())).collect();
        let device_referral = get_referral_by_referred_device_id(self, device_id)?.map(ReferralRecord::from);
        Ok(ReferralUseFactsRecord {
            referred_username,
            referred_status,
            wallet_first_subscription_at,
            device_wallets,
            device_referral,
        })
    }

    fn get_referral_by_referred_username(&mut self, username: &str) -> Result<Option<ReferralRecord>, DatabaseError> {
        Ok(get_referral_by_username(self, username)?.map(ReferralRecord::from))
    }

    fn delete_rewards_verification_delay(&mut self, username: &str) -> Result<(), DatabaseError> {
        set_rewards_verification(self, username, RewardStatus::Unverified, None)
    }

    fn set_rewards_verification_delay(&mut self, username: &str, verify_after: DateTime) -> Result<(), DatabaseError> {
        set_rewards_verification(self, username, RewardStatus::Pending, Some(verify_after))
    }

    fn update_referral_verified(&mut self, referral_id: i32, referrer_username: &str, referrer_status: &PrimitiveRewardStatus, referred_username: &str) -> Result<Vec<RewardEvent>, DatabaseError> {
        Ok(reward_events(set_referral_verified(self, referral_id, referrer_username, referrer_status, referred_username)?))
    }

    fn add_referral(
        &mut self,
        referrer_username: &str,
        referred_username: &str,
        device_id: i32,
        risk_signal_id: Option<i32>,
        verified_at: Option<DateTime>,
        referrer_status: &PrimitiveRewardStatus,
    ) -> Result<Vec<RewardEvent>, DatabaseError> {
        add_referral(
            self,
            NewRewardReferralRow {
                referrer_username: referrer_username.to_string(),
                referred_username: referred_username.to_string(),
                referred_device_id: device_id,
                risk_signal_id,
                verified_at: verified_at.map(Into::into),
            },
        )?;

        let events = if verified_at.is_some() {
            add_referral_verified_events(self, referrer_username, referrer_status, referred_username)?
        } else if *referrer_status != PrimitiveRewardStatus::Attribution {
            vec![add_event(self, referrer_username, RewardEventType::InvitePending)?]
        } else {
            vec![]
        };
        Ok(reward_events(events))
    }

    fn add_referral_attempt(&mut self, referrer_username: &str, wallet_id: i32, device_id: i32, risk_signal_id: Option<i32>, reason: &str) -> Result<(), DatabaseError> {
        diesel::insert_into(crate::schema::rewards_referral_attempts::table)
            .values(ReferralAttemptRow {
                referrer_username: referrer_username.to_string(),
                wallet_id,
                device_id,
                risk_signal_id,
                reason: reason.to_string(),
            })
            .execute(&mut self.connection)?;
        Ok(())
    }

    fn get_wallet_id_by_username(&mut self, username: &str) -> Result<i32, DatabaseError> {
        let username = require_username(self, UsernameLookup::Username(username))?;
        Ok(username.wallet_id)
    }

    fn get_referrer_username(&mut self, referred_username: &str) -> Result<Option<String>, DatabaseError> {
        let referral = get_referral_by_username(self, referred_username)?;
        Ok(referral.map(|r| r.referrer_username))
    }

    fn get_address_by_username(&mut self, username: &str) -> Result<String, DatabaseError> {
        let username_row = require_username(self, UsernameLookup::Username(username))?;
        let wallet = wallet_row_by_id(self, username_row.wallet_id)?;
        Ok(wallet.wallet_id.address().to_string())
    }

    fn get_referrals_count_since(&mut self, referrer_username: &str, since: DateTime) -> Result<i64, DatabaseError> {
        use crate::schema::rewards_referrals::dsl;
        Ok(dsl::rewards_referrals
            .filter(dsl::referrer_username.eq(referrer_username))
            .filter(dsl::created_at.ge(DateTimeRow::from(since)))
            .count()
            .get_result(&mut self.connection)?)
    }

    fn get_rewards_leaderboard(&mut self) -> Result<ReferralLeaderboard, DatabaseError> {
        let points_per_referral = i64::from(RewardEventType::InviteNew.points());
        let now = DateTime::now();
        let leaders = |duration| -> Result<Vec<ReferralLeader>, DatabaseError> {
            let referrers = get_top_referrers_since(self, &[RewardEventType::InviteNew], now - duration, LEADERBOARD_LIMIT)?;
            Ok(referrers
                .into_iter()
                .map(|(username, referrals)| ReferralLeader {
                    username,
                    referrals: referrals as i32,
                    points: (referrals * points_per_referral) as i32,
                })
                .collect())
        };
        let [daily, weekly, monthly] = [DAY, DAY * 7, DAY * 30].map(leaders);
        Ok(ReferralLeaderboard {
            daily: daily?,
            weekly: weekly?,
            monthly: monthly?,
        })
    }

    fn set_rewards_disabled(&mut self, username: &str, reason: &str, comment: &str) -> Result<i32, DatabaseError> {
        use crate::schema::rewards::dsl;
        self.transaction(|client| {
            diesel::update(dsl::rewards.filter(dsl::username.eq(username)))
                .set((dsl::status.eq(RewardStatus::Disabled), dsl::disable_reason.eq(reason), dsl::comment.eq(comment)))
                .execute(&mut client.connection)?;
            Ok(add_event(client, username, RewardEventType::Disabled)?.id)
        })
    }

    fn get_usernames_by_filter(&mut self, filters: Vec<RewardsFilter>) -> Result<Vec<String>, DatabaseError> {
        use crate::schema::rewards::dsl;
        Ok(dsl::rewards.filter(matching(filters)).select(dsl::username).load(&mut self.connection)?)
    }

    fn get_eligible_wallet_id(&mut self, username: &str, eligibility: RewardsEligibilityConfig) -> Result<Option<i32>, DatabaseError> {
        let username_row = require_username(self, UsernameLookup::Username(username))?;
        let rewards = require_rewards(self, &username_row.username)?;

        if *rewards.status != PrimitiveRewardStatus::Unverified {
            return Ok(None);
        }

        if rewards.verify_after.is_some_and(|verify_after| *verify_after > DateTime::now()) {
            return Ok(None);
        }

        let wallet_id = username_row.wallet_id;
        let first_subscription_at = first_subscription_dates(self, vec![wallet_id])?.remove(&wallet_id).filter(|created_at| *created_at <= eligibility.activity_cutoff);
        let Some(first_subscription_at) = first_subscription_at else {
            return Ok(None);
        };

        if last_activity_date(self, wallet_id)?.is_none_or(|last_activity_at| last_activity_at < eligibility.activity_cutoff) {
            return Ok(None);
        }

        let transactions_count = confirmed_transactions_count_since(self, wallet_id, first_subscription_at)?;
        Ok((transactions_count >= eligibility.transactions_required).then_some(wallet_id))
    }

    fn update_rewards_verified(&mut self, username: &str) -> Result<Vec<i32>, DatabaseError> {
        use crate::schema::rewards::dsl;
        diesel::update(dsl::rewards.filter(dsl::username.eq(username))).set(dsl::status.eq(RewardStatus::Verified)).execute(&mut self.connection)?;
        let enabled_event = add_event(self, username, RewardEventType::Enabled)?;
        let referral_events = match get_referral_by_username(self, username)?.filter(|referral| referral.verified_at.is_none()) {
            Some(referral) => {
                let referrer_status = *require_rewards(self, &referral.referrer_username)?.status;
                set_referral_verified(self, referral.id, &referral.referrer_username, &referrer_status, username)?
            }
            None => vec![],
        };
        Ok([vec![enabled_event], referral_events].concat().into_iter().map(|event| event.id).collect())
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use primitives::rewards::RewardStatus;
    use primitives::{Asset, Chain, DAY, DateTime, HOUR, Transaction, TransactionId, TransactionState};

    use crate::testkit::rewards_user_mock::RewardsUser;
    use crate::{AssetsRepository, Database, DatabaseError, RewardsEligibilityConfig, RewardsFilter, RewardsRepository, RewardsVerification, TransactionsRepository};

    #[tokio::test]
    async fn test_referral_lifecycle() {
        let verify_after = DateTime::now() + DAY;
        Database::mock()
            .run(move |client| {
                let referrer = RewardsUser::mock(client, "referrer")?;
                let referred = RewardsUser::mock(client, "referred")?;
                assert_eq!(client.get_or_add_reward_identity(referred.wallet_id, referred.device_id)?.username, referred.username);

                client.set_rewards_verification_delay(&referred.username, verify_after)?;
                let delayed = client.get_rewards_verification(&referred.username)?;
                assert_eq!((delayed.status, delayed.verify_after.is_some()), (RewardStatus::Pending, true));

                let pending = client.add_referral(&referrer.username, &referred.username, referred.device_id, None, None, &RewardStatus::Verified)?;
                assert_eq!(pending.iter().map(|event| event.username.as_str()).collect::<Vec<_>>(), ["referrer"]);
                assert_eq!(client.get_referrer_info(&referrer.username)?.referral_count, 1);
                assert_eq!(client.get_referrer_username(&referred.username)?, Some(referrer.username.clone()));
                assert_eq!(client.get_referrals_count_since(&referrer.username, DateTime::now() - HOUR)?, 1);

                let facts = client.get_referral_use_facts(referred.wallet_id, referred.device_id)?;
                assert_eq!(facts.referred_status, Some(RewardStatus::Pending));
                assert_eq!(facts.device_wallets, [(referred.wallet_id, facts.wallet_first_subscription_at)]);
                assert!(facts.wallet_first_subscription_at.is_some());
                assert!(facts.device_referral.is_some_and(|referral| referral.verified_at.is_none()));

                client.delete_rewards_verification_delay(&referred.username)?;
                assert_eq!(
                    client.get_rewards_verification(&referred.username)?,
                    RewardsVerification {
                        status: RewardStatus::Unverified,
                        verify_after: None
                    }
                );

                assert_eq!(client.update_rewards_verified(&referred.username)?.len(), 3);
                assert_eq!(client.update_rewards_verified(&referred.username)?.len(), 1);
                assert_eq!(client.get_rewards_record(&referrer.username)?.points, 100);
                assert_eq!(client.get_rewards_record(&referred.username)?.points, 110);
                assert_eq!(client.get_usernames_by_filter(vec![RewardsFilter::Statuses(vec![RewardStatus::Verified])])?, std::slice::from_ref(&referred.username));

                client.set_username(referred.wallet_id, "Renamed")?;
                assert_eq!(client.get_referral_code("renamed")?, Some("Renamed".to_string()));
                assert_eq!(client.get_referral_code(&referred.username)?, None);
                assert_eq!(client.get_reward_identity(referred.wallet_id)?.wallet_address, "referred");
                Ok::<_, DatabaseError>(())
            })
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_get_eligible_wallet_id() {
        Database::mock()
            .run(|client| {
                let user = RewardsUser::mock(client, "0xfrom")?;
                let subscribed_at = client.get_referral_use_facts(user.wallet_id, user.device_id)?.wallet_first_subscription_at.unwrap();
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                client.set_transactions(
                    [("0x1", TransactionState::Confirmed), ("0x2", TransactionState::Confirmed), ("0x3", TransactionState::Pending)]
                        .map(|(hash, state)| Transaction {
                            id: TransactionId::new(Chain::Ethereum, hash.to_string()),
                            state,
                            created_at: subscribed_at + HOUR,
                            ..Transaction::mock()
                        })
                        .to_vec(),
                )?;
                let eligibility = |activity_cutoff, transactions_required| RewardsEligibilityConfig { activity_cutoff, transactions_required };

                assert_eq!(client.get_eligible_wallet_id(&user.username, eligibility(subscribed_at, 2))?, Some(user.wallet_id));
                assert_eq!(client.get_eligible_wallet_id(&user.username, eligibility(subscribed_at, 3))?, None);
                assert_eq!(client.get_eligible_wallet_id(&user.username, eligibility(subscribed_at - HOUR, 2))?, None);
                assert_eq!(client.get_eligible_wallet_id(&user.username, eligibility(subscribed_at + HOUR, 2))?, None);
                Ok::<_, DatabaseError>(())
            })
            .await
            .unwrap();
    }
}
