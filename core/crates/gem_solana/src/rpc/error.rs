use gem_jsonrpc::types::TypedJsonRpcError;
use serde::Deserialize;

use crate::models::TransactionError;

pub type SolanaRpcError = TypedJsonRpcError<SolanaErrorData>;

#[derive(Debug, Default, Deserialize)]
pub struct SolanaErrorData {
    data: Option<SolanaErrorDetail>,
}

#[derive(Debug, Deserialize)]
struct SolanaErrorDetail {
    err: Option<TransactionError>,
}

impl SolanaErrorData {
    pub fn transaction_error(self) -> Option<TransactionError> {
        self.data?.err
    }
}
