use serde::Deserialize;

use super::assets::Asset;
use super::common::Data;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub id: String,
    pub external_transaction_id: Option<String>,
    pub status: String,
    pub failure_reason: Option<String>,
    pub base_currency_amount: Option<f64>,
    pub quote_currency_amount: Option<f64>,
    pub base_currency: Asset,
    pub quote_currency: Option<Asset>,
    pub crypto_transaction_id: Option<String>,
    pub network_fee_amount: Option<f64>,
    pub extra_fee_amount: Option<f64>,
    pub fee_amount: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WebhookEvent {
    TransactionAbandoned,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum WebhookPayload {
    Wrapped(Data<Transaction>),
    Bare(Transaction),
    Event(WebhookEvent),
}
