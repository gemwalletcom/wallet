use std::error::Error;

use gem_jsonrpc::types::{JsonRpcError, JsonRpcResult};
use primitives::SignerError;

const PREFLIGHT_FAILURE_CODE: i32 = -32002;
const INSUFFICIENT_LAMPORTS_ERROR: &str = "custom program error: 0x1";
const INSUFFICIENT_FUNDS_ERRORS: [&str; 3] = ["Insufficient funds for fee", "with insufficient funds for rent", "no record of a prior credit"];

pub fn map_transaction_broadcast_response_from_str(response: &str) -> Result<String, Box<dyn Error + Sync + Send>> {
    Ok(serde_json::from_str::<JsonRpcResult<String>>(response)?.take()?)
}

pub fn map_transaction_broadcast_error(error: JsonRpcError) -> Box<dyn Error + Sync + Send> {
    if is_insufficient_funds(&error) { Box::new(SignerError::InsufficientFunds) } else { Box::new(error) }
}

fn is_insufficient_funds(error: &JsonRpcError) -> bool {
    error.code == PREFLIGHT_FAILURE_CODE && (error.message.ends_with(INSUFFICIENT_LAMPORTS_ERROR) || INSUFFICIENT_FUNDS_ERRORS.iter().any(|text| error.message.contains(text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preflight_error(message: &str) -> JsonRpcError {
        JsonRpcError {
            code: PREFLIGHT_FAILURE_CODE,
            message: format!("Transaction simulation failed: {message}"),
        }
    }

    #[test]
    fn test_map_transaction_broadcast_error() {
        for message in [
            "Error processing Instruction 2: custom program error: 0x1",
            "Insufficient funds for fee",
            "Transaction results in an account (3) with insufficient funds for rent",
            "Attempt to debit an account but found no record of a prior credit.",
        ] {
            let error = map_transaction_broadcast_error(preflight_error(message));
            assert_eq!(error.downcast_ref::<SignerError>(), Some(&SignerError::InsufficientFunds), "{message}");
        }

        for error in [
            preflight_error("Error processing Instruction 3: custom program error: 0x1771"),
            preflight_error("Blockhash not found"),
            JsonRpcError {
                code: -32603,
                message: "Insufficient funds for fee".to_string(),
            },
        ] {
            let message = error.message.clone();
            assert!(map_transaction_broadcast_error(error).downcast_ref::<JsonRpcError>().is_some(), "{message}");
        }
    }
}
