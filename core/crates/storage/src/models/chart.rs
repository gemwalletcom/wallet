use primitives::DateTime;

use crate::models::PriceRow;
use crate::sql_types::DateTimeRow;

#[derive(Debug, Clone)]
pub(crate) struct ChartRow {
    pub price_id: String,
    pub price: f64,
    pub created_at: DateTimeRow,
}

impl ChartRow {
    pub fn new(price_id: String, price: f64, created_at: DateTime) -> Self {
        ChartRow {
            price_id,
            price,
            created_at: created_at.into(),
        }
    }

    pub fn from_price(price: PriceRow) -> Self {
        ChartRow {
            price_id: price.id.to_string(),
            price: price.price,
            created_at: price.last_updated_at,
        }
    }
}
