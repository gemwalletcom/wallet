use primitives::StakeType;

use crate::models::TransactionPayload;
use crate::signer::build_delegation_pool_transaction_payload;

pub fn build_delegation_pool_payload_data(stake_type: &StakeType, amount: &str) -> Result<Option<String>, serde_json::Error> {
    build_delegation_pool_transaction_payload(stake_type, amount)
        .map(|payload| serde_json::to_string(&TransactionPayload::from(payload)))
        .transpose()
}
