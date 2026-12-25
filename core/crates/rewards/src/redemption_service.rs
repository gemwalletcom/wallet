use num_bigint::BigUint;
use primitives::{Asset, TransactionId};
use std::error::Error;

#[derive(Clone)]
pub struct RedemptionAsset {
    pub asset: Asset,
    pub value: BigUint,
}

#[derive(Clone)]
pub struct RedemptionRequest {
    pub recipient_address: String,
    pub asset: Option<RedemptionAsset>,
}

pub struct RedemptionResult {
    pub transaction_id: TransactionId,
}

pub trait RedemptionService: Send + Sync {
    fn process_redemption(&self, request: RedemptionRequest) -> impl std::future::Future<Output = Result<RedemptionResult, Box<dyn Error + Send + Sync>>> + Send;
}
