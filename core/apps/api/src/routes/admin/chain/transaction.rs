use std::sync::Arc;

use axum::extract::State;
use chain_providers::TransactionIdRequest;
use primitives::{DateTime, Transaction, TransactionStateRequest, TransactionUpdate};
use serde::Deserialize;
use services::chain::ChainClient;

use crate::auth::api_client::ChainRead;
use crate::error::ApiError;
use crate::request::{AddressParam, ChainParam, Path, Query, TransactionHashParam, lenient, timestamp};
use crate::response::ApiResponse;

#[derive(Deserialize)]
pub struct TransactionQuery {
    #[serde(default, deserialize_with = "lenient")]
    block_number: Option<u64>,
}

#[derive(Deserialize)]
pub struct TransactionStatusQuery {
    #[serde(default, deserialize_with = "lenient")]
    sender_address: Option<AddressParam>,
    #[serde(default, deserialize_with = "timestamp")]
    created_at: Option<DateTime>,
    #[serde(default, deserialize_with = "timestamp")]
    from_timestamp: Option<DateTime>,
    #[serde(default, deserialize_with = "lenient")]
    block_number: Option<u64>,
}

pub async fn get_transaction(_permission: ChainRead, Path((chain, hash)): Path<(ChainParam, TransactionHashParam)>, Query(query): Query<TransactionQuery>, State(client): State<Arc<ChainClient>>) -> Result<ApiResponse<Option<Transaction>>, ApiError> {
    Ok(client.get_transaction_by_hash(TransactionIdRequest::new(chain.0, hash.0, query.block_number)).await?.into())
}

pub async fn get_transaction_status(
    _permission: ChainRead,
    Path((chain, hash)): Path<(ChainParam, TransactionHashParam)>,
    Query(query): Query<TransactionStatusQuery>,
    State(client): State<Arc<ChainClient>>,
) -> Result<ApiResponse<TransactionUpdate>, ApiError> {
    let request = TransactionStateRequest {
        id: hash.0,
        sender_address: query.sender_address.map(|address| address.0).unwrap_or_default(),
        created_at: query.created_at.or(query.from_timestamp).unwrap_or_default(),
        block_number: query.block_number.unwrap_or_default(),
    };
    Ok(client.get_transaction_status(chain.0, request).await?.into())
}
