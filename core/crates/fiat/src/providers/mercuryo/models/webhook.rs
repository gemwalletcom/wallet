use serde::Deserialize;
use serde_serializers::deserialize_option_f64_from_str;

#[derive(Debug, Deserialize, Clone)]
pub struct Webhook {
    pub data: WebhookData,
}

#[derive(Debug, Deserialize, Clone)]
pub struct WebhookData {
    pub id: String,
    pub merchant_transaction_id: String,
    #[serde(rename = "type")]
    pub transaction_type: String,
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_option_f64_from_str")]
    pub fiat_amount: Option<f64>,
    pub fiat_currency: Option<String>,
    pub tx: Option<WebhookTransaction>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct WebhookTransaction {
    pub id: Option<String>,
}
