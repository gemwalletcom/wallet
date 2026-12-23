use std::error::Error;

use gem_jsonrpc::types::{JsonRpcError, JsonRpcResult};

use crate::rpc::SolanaRpcError;

pub fn map_transaction_broadcast_response_from_str(response: &str) -> Result<String, Box<dyn Error + Sync + Send>> {
    Ok(serde_json::from_str::<JsonRpcResult<String, SolanaRpcError>>(response)?.take().map_err(map_transaction_broadcast_error)?)
}

pub fn map_transaction_broadcast_error(error: SolanaRpcError) -> JsonRpcError {
    match error.payload.transaction_error() {
        Some(reason) => JsonRpcError {
            message: format!("{}: {reason}", error.error.message),
            ..error.error
        },
        None => error.error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_transaction_broadcast_response_from_str() {
        let error = |response: &str| map_transaction_broadcast_response_from_str(response).unwrap_err().to_string();

        assert_eq!(
            map_transaction_broadcast_response_from_str(r#"{"jsonrpc":"2.0","result":"5VERv8NMvzbJMEkV8xnrLkEaWRtSz9CosKDYjCJjBRnbJLgp8uirBgmQpjKhoR4tjF3ZpRzrFmBV6UjKdiSZkQUW","id":1}"#).unwrap(),
            "5VERv8NMvzbJMEkV8xnrLkEaWRtSz9CosKDYjCJjBRnbJLgp8uirBgmQpjKhoR4tjF3ZpRzrFmBV6UjKdiSZkQUW"
        );
        assert_eq!(error(include_str!("../../testdata/broadcast_blockhash_not_found.json")), "Transaction simulation failed: BlockhashNotFound (-32002)");
        assert_eq!(error(include_str!("../../testdata/broadcast_invalid_account_for_fee.json")), "Transaction simulation failed: InvalidAccountForFee (-32002)");
        assert_eq!(error(include_str!("../../testdata/broadcast_simulation_failed_without_data.json")), "Transaction simulation failed (-32002)");
    }
}
