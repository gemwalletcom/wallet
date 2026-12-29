use diesel::prelude::*;
use diesel::result::Error as DieselError;
use primitives::{DateTime, RedemptionStatus as PrimitiveRedemptionStatus, RewardRedemption, RewardRedemptionOption, RewardRedemptionType as PrimitiveRewardRedemptionType};

use crate::models::{AssetRow, NewRewardRedemptionRow, RedemptionOptionFull, RewardRedemptionOptionRow, RewardRedemptionRow};
use crate::repositories::rewards_repository::require_rewards;
use crate::repositories::{Condition, QueryFilter, matching};
use crate::sql_types::{DateTimeRow, RedemptionStatus, RewardRedemptionType};
use crate::{DatabaseClient, DatabaseError, DieselResultExt};

#[derive(Debug, Clone, PartialEq)]
pub struct RedemptionRecord {
    pub username: String,
    pub option_id: String,
    pub wallet_id: i32,
    pub status: PrimitiveRedemptionStatus,
}

#[derive(Debug, Clone)]
pub enum RedemptionFilter {
    Ids(Vec<i32>),
}

impl QueryFilter<crate::schema::rewards_redemptions::table> for RedemptionFilter {
    fn condition(self) -> Condition<crate::schema::rewards_redemptions::table> {
        use crate::schema::rewards_redemptions::dsl::*;
        match self {
            RedemptionFilter::Ids(values) => Box::new(id.eq_any(values)),
        }
    }
}

#[derive(Debug, Clone)]
pub enum RedemptionUpdate {
    Status(PrimitiveRedemptionStatus),
    TransactionId(String),
    Error(String),
}

pub trait RewardsRedemptionsRepository {
    fn add_redemption(&mut self, username: &str, option_id: &str, device_id: i32, wallet_id: i32) -> Result<RewardRedemption, DatabaseError>;
    fn get_redemption(&mut self, redemption_id: i32) -> Result<RedemptionRecord, DatabaseError>;
    fn get_redemptions(&mut self, wallet_id: i32) -> Result<Vec<RewardRedemption>, DatabaseError>;
    fn update_redemptions(&mut self, filters: Vec<RedemptionFilter>, updates: Vec<RedemptionUpdate>) -> Result<usize, DatabaseError>;
    fn get_redemption_options(&mut self, types: &[PrimitiveRewardRedemptionType]) -> Result<Vec<RewardRedemptionOption>, DatabaseError>;
    fn get_redemption_option(&mut self, id: &str) -> Result<RewardRedemptionOption, DatabaseError>;
    fn get_redemptions_count_since(&mut self, username: &str, since: DateTime) -> Result<i64, DatabaseError>;
}

fn insert_redemption(client: &mut DatabaseClient, username: &str, points: i32, redemption: NewRewardRedemptionRow) -> Result<RewardRedemptionRow, DieselError> {
    use crate::schema::{rewards, rewards_redemption_options, rewards_redemptions};
    use diesel::Connection;

    if points < 0 {
        return Err(DieselError::RollbackTransaction);
    }

    client.connection.transaction(|conn| {
        let rows_updated = diesel::update(rewards_redemption_options::table.filter(rewards_redemption_options::id.eq(&redemption.option_id).and(rewards_redemption_options::remaining.gt(0))))
            .set(rewards_redemption_options::remaining.eq(rewards_redemption_options::remaining - 1))
            .execute(conn)?;

        if rows_updated == 0 {
            return Err(DieselError::NotFound);
        }

        if points > 0 {
            diesel::update(rewards::table.filter(rewards::username.eq(username).and(rewards::points.ge(points))))
                .set(rewards::points.eq(rewards::points - points))
                .returning(rewards::username)
                .get_result::<String>(conn)?;
        }

        diesel::insert_into(rewards_redemptions::table).values(&redemption).returning(RewardRedemptionRow::as_returning()).get_result(conn)
    })
}

impl RewardsRedemptionsRepository for DatabaseClient {
    fn add_redemption(&mut self, username: &str, option_id: &str, device_id: i32, wallet_id: i32) -> Result<RewardRedemption, DatabaseError> {
        let option = self.get_redemption_option(option_id)?;
        if require_rewards(self, username)?.points < option.points {
            return Err(DatabaseError::Error("Not enough points".into()));
        }

        if !option.is_available() {
            return Err(DatabaseError::Error("Redemption option is no longer available".into()));
        }

        let redemption = insert_redemption(
            self,
            username,
            option.points,
            NewRewardRedemptionRow {
                username: username.to_string(),
                option_id: option_id.to_string(),
                device_id,
                wallet_id,
                status: RedemptionStatus::Pending,
            },
        )?;

        Ok(redemption.as_primitive(option))
    }

    fn get_redemption(&mut self, redemption_id: i32) -> Result<RedemptionRecord, DatabaseError> {
        use crate::schema::rewards_redemptions::dsl;
        let row = dsl::rewards_redemptions
            .find(redemption_id)
            .select(RewardRedemptionRow::as_select())
            .first(&mut self.connection)
            .or_not_found_internal(redemption_id.to_string())?;
        Ok(RedemptionRecord {
            username: row.username,
            option_id: row.option_id,
            wallet_id: row.wallet_id,
            status: row.status.0,
        })
    }

    fn get_redemptions(&mut self, wallet_id: i32) -> Result<Vec<RewardRedemption>, DatabaseError> {
        use crate::schema::{assets, rewards_redemption_options, rewards_redemptions};
        let rows: Vec<(RewardRedemptionRow, RewardRedemptionOptionRow, Option<AssetRow>)> = rewards_redemptions::table
            .filter(rewards_redemptions::wallet_id.eq(wallet_id))
            .inner_join(rewards_redemption_options::table.on(rewards_redemptions::option_id.eq(rewards_redemption_options::id)))
            .left_join(assets::table.on(rewards_redemption_options::asset_id.eq(assets::id.nullable())))
            .order(rewards_redemptions::id.desc())
            .select((RewardRedemptionRow::as_select(), RewardRedemptionOptionRow::as_select(), Option::<AssetRow>::as_select()))
            .load(&mut self.connection)?;
        rows.into_iter().map(|(row, option, asset)| Ok(row.as_primitive(RedemptionOptionFull::new(option, asset).as_primitive()?))).collect()
    }

    fn update_redemptions(&mut self, filters: Vec<RedemptionFilter>, updates: Vec<RedemptionUpdate>) -> Result<usize, DatabaseError> {
        use crate::schema::rewards_redemptions::dsl;
        Ok(updates.into_iter().try_fold(0, |total, update| {
            let target = dsl::rewards_redemptions.filter(matching(filters.clone()));
            let updated = match update {
                RedemptionUpdate::Status(value) => diesel::update(target).set(dsl::status.eq(RedemptionStatus::from(value))).execute(&mut self.connection)?,
                RedemptionUpdate::TransactionId(value) => diesel::update(target).set(dsl::transaction_hash.eq(value)).execute(&mut self.connection)?,
                RedemptionUpdate::Error(value) => diesel::update(target).set(dsl::error.eq(value)).execute(&mut self.connection)?,
            };
            Ok::<_, DieselError>(total + updated)
        })?)
    }

    fn get_redemption_options(&mut self, types: &[PrimitiveRewardRedemptionType]) -> Result<Vec<RewardRedemptionOption>, DatabaseError> {
        use crate::schema::{assets, rewards_redemption_options};
        let types: Vec<RewardRedemptionType> = types.iter().copied().map(RewardRedemptionType::from).collect();
        let results: Vec<(RewardRedemptionOptionRow, Option<AssetRow>)> = rewards_redemption_options::table
            .filter(rewards_redemption_options::redemption_type.eq_any(types))
            .left_join(assets::table.on(rewards_redemption_options::asset_id.eq(assets::id.nullable())))
            .select((RewardRedemptionOptionRow::as_select(), Option::<AssetRow>::as_select()))
            .load(&mut self.connection)?;
        results.into_iter().map(|(option, asset)| RedemptionOptionFull::new(option, asset).as_primitive()).collect()
    }

    fn get_redemption_option(&mut self, id: &str) -> Result<RewardRedemptionOption, DatabaseError> {
        use crate::schema::{assets, rewards_redemption_options};
        let (option, asset) = rewards_redemption_options::table
            .filter(rewards_redemption_options::id.eq(id))
            .left_join(assets::table.on(rewards_redemption_options::asset_id.eq(assets::id.nullable())))
            .select((RewardRedemptionOptionRow::as_select(), Option::<AssetRow>::as_select()))
            .first::<(RewardRedemptionOptionRow, Option<AssetRow>)>(&mut self.connection)
            .or_not_found_for::<RedemptionOptionFull>(id.to_string())?;
        RedemptionOptionFull::new(option, asset).as_primitive()
    }

    fn get_redemptions_count_since(&mut self, username: &str, since: DateTime) -> Result<i64, DatabaseError> {
        use crate::schema::rewards_redemptions::dsl;
        Ok(dsl::rewards_redemptions
            .filter(dsl::username.eq(username))
            .filter(dsl::created_at.ge(DateTimeRow::from(since)))
            .count()
            .get_result(&mut self.connection)?)
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use diesel::prelude::*;
    use primitives::{Asset, AssetId, Chain, DateTime, RedemptionStatus, RewardRedemptionType};

    use crate::models::RewardRedemptionOptionRow;
    use crate::sql_types::{DateTimeRow, RewardRedemptionType as RewardRedemptionTypeRow};
    use crate::testkit::rewards_user_mock::RewardsUser;
    use crate::{AssetsRepository, ChainsRepository, Database, DatabaseError, RewardsRedemptionsRepository};

    #[tokio::test]
    async fn test_get_redemptions_lists_one_wallets_redemptions_newest_first() {
        let (redemptions, other_redemptions, ids) = Database::mock()
            .run(|client| {
                client.add_chains(vec![Chain::Ethereum])?;
                client.add_assets(vec![Asset::from_chain(Chain::Ethereum).as_basic_primitive()])?;
                let RewardsUser { device_id, wallet_id, username } = RewardsUser::mock(client, "0x0000000000000000000000000000000000000001")?;
                let other = RewardsUser::mock(client, "0x0000000000000000000000000000000000000002")?;
                diesel::insert_into(crate::schema::rewards_redemption_options::table)
                    .values(RewardRedemptionOptionRow {
                        id: "test_eth".to_string(),
                        redemption_type: RewardRedemptionTypeRow::from(RewardRedemptionType::Asset),
                        points: 0,
                        asset_id: Some(AssetId::from_chain(Chain::Ethereum).into()),
                        value: "1".to_string(),
                        remaining: Some(10),
                        updated_at: DateTimeRow::from(DateTime::now()),
                        created_at: DateTimeRow::from(DateTime::now()),
                    })
                    .execute(&mut client.connection)?;
                let first = client.add_redemption(&username, "test_eth", device_id, wallet_id)?;
                let second = client.add_redemption(&username, "test_eth", device_id, wallet_id)?;
                Ok::<_, DatabaseError>((client.get_redemptions(wallet_id)?, client.get_redemptions(other.wallet_id)?, vec![second.id, first.id]))
            })
            .await
            .unwrap();

        assert_eq!(redemptions.iter().map(|redemption| redemption.id).collect::<Vec<_>>(), ids);
        assert!(
            redemptions
                .iter()
                .all(|redemption| redemption.option.id == "test_eth" && redemption.option.asset.is_some() && redemption.status == RedemptionStatus::Pending)
        );
        assert!(other_redemptions.is_empty());
    }
}
