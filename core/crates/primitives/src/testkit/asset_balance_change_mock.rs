use num_bigint::BigInt;

use crate::{AssetBalanceChange, AssetId, DateTime};

impl AssetBalanceChange {
    pub fn mock(asset_id: AssetId, value: i64, timestamp: i64) -> Self {
        Self {
            asset_id,
            value: BigInt::from(value),
            created_at: DateTime::from_timestamp(timestamp),
        }
    }
}
