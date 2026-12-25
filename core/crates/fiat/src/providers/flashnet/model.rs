use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetOnrampRequest {
    pub destination_chain: String,
    pub destination_asset: String,
    pub recipient_address: String,
    #[serde(flatten)]
    pub amount: FlashnetOnrampAmount,
    pub affiliate_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum FlashnetOnrampAmount {
    Destination { amount: String, amount_mode: String },
    Payment { amount_fiat_usd: String },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetOnrampResponse {
    pub order_id: String,
    pub payment_links: FlashnetPaymentLinks,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetPaymentLinks {
    pub cash_app: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetRoutesResponse {
    pub routes: Vec<FlashnetRoute>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetEstimateResponse {
    pub estimated_out: String,
    pub fee_bps: u32,
    pub app_fees: Vec<FlashnetEstimateAppFee>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetEstimateAppFee {
    pub affiliate_id: String,
    pub fee_bps: u32,
    pub amount: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetRoute {
    pub source_chain: String,
    pub source_asset: String,
    pub destination: FlashnetRouteAsset,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetRouteAsset {
    pub chain: String,
    pub asset: String,
    pub contract_address: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetWebhookPayload {
    pub event: String,
    pub data: FlashnetWebhookData,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetWebhookData {
    pub id: String,
    pub status: Option<String>,
    pub destination: Option<FlashnetDestination>,
    pub error: Option<FlashnetError>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FlashnetError {
    pub code: Option<String>,
}

impl FlashnetWebhookData {
    pub fn into_order(self) -> Option<FlashnetOrder> {
        let status = self.status?;

        Some(FlashnetOrder {
            id: self.id,
            status,
            destination: self.destination,
            error_code: self.error.and_then(|error| error.code),
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetOrder {
    pub id: String,
    pub status: String,
    pub destination: Option<FlashnetDestination>,
    pub error_code: Option<String>,
}

impl FlashnetOrder {
    pub fn destination_tx_hash(&self) -> Option<&str> {
        self.destination.as_ref().and_then(|destination| destination.tx_hash.as_deref())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashnetDestination {
    pub tx_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimateQuery {
    pub source_chain: &'static str,
    pub source_asset: &'static str,
    pub destination_chain: String,
    pub destination_asset: String,
    pub amount: String,
    pub affiliate_id: String,
}
