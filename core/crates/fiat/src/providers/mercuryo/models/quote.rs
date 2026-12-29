use serde::{Deserialize, Serialize};
use serde_serializers::deserialize_f64_from_str;

#[derive(Debug, Deserialize, Clone)]
pub struct Quote {
    #[serde(deserialize_with = "deserialize_f64_from_str")]
    pub amount: f64,
    pub currency: String,
    #[serde(deserialize_with = "deserialize_f64_from_str")]
    pub fiat_amount: f64,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum QuoteData {
    Quote(Quote),
    Empty { currency: String, fiat_currency: String },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuoteQuery {
    pub from: String,
    pub to: String,
    pub amount: f64,
    pub network: String,
    pub widget_id: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuoteSellQuery {
    pub from: String,
    pub to: String,
    #[serde(rename = "type")]
    pub quote_type: String,
    pub amount: f64,
    pub network: String,
    pub widget_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::mercuryo::models::Response;

    #[test]
    fn test_quote_data() {
        let quote: Response<QuoteData> = serde_json::from_str(include_str!("../../../../testdata/mercuryo/quote_buy.json")).unwrap();
        let empty: Response<QuoteData> = serde_json::from_str(include_str!("../../../../testdata/mercuryo/quote_buy_empty.json")).unwrap();

        assert!(matches!(quote.data, QuoteData::Quote(quote) if quote.amount == 0.064093));
        assert!(matches!(empty.data, QuoteData::Empty { currency, fiat_currency } if currency == "ETH" && fiat_currency == "USD"));
    }
}
