use std::str::FromStr;

use diesel::prelude::*;
use num_bigint::BigInt;
use primitives::AssetBalanceChange;

use crate::DatabaseError;
use crate::sql_types::{AssetId, DateTimeRow};

#[derive(Debug, Clone, Queryable, Selectable, Insertable)]
#[diesel(table_name = crate::schema::balances_changes)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub(crate) struct BalanceChangeRow {
    pub address_id: i32,
    pub asset_id: AssetId,
    pub value: String,
    pub created_at: DateTimeRow,
}

impl BalanceChangeRow {
    pub fn from_primitive(address_id: i32, change: AssetBalanceChange) -> Self {
        Self {
            address_id,
            asset_id: change.asset_id.into(),
            value: change.value.to_string(),
            created_at: change.created_at.into(),
        }
    }

    pub fn as_primitive(&self) -> Result<AssetBalanceChange, DatabaseError> {
        Ok(AssetBalanceChange {
            asset_id: self.asset_id.0.clone(),
            value: BigInt::from_str(&self.value).map_err(|error| DatabaseError::Error(format!("Balance change of address {} has an invalid value: {error}", self.address_id)))?,
            created_at: self.created_at.into(),
        })
    }
}
