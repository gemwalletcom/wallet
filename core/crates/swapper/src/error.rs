use std::fmt::Debug;

use gem_client::ClientError;
use gem_jsonrpc::types::{JsonRpcError, JsonRpcErrorResponse};
use num_bigint::BigInt;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::alien::AlienError;

pub const INVALID_AMOUNT: &str = "Invalid amount";
pub const INVALID_ADDRESS: &str = "Invalid address";
pub(crate) const EXECUTION_REVERTED: &str = "execution reverted";

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case", tag = "type", content = "message")]
pub enum SwapperError {
    NotSupportedChain,
    NotSupportedAsset,
    NoAvailableProvider,
    InputAmountError { min_amount: Option<String> },
    InvalidRoute,
    ComputeQuoteError(String),
    TransactionError(String),
    NoQuoteAvailable,
    Offline,
}

impl std::fmt::Display for SwapperError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotSupportedAsset => write!(f, "Not supported asset"),
            Self::NotSupportedChain => write!(f, "Not supported chain"),
            Self::NoAvailableProvider => write!(f, "No available provider"),
            Self::InputAmountError { min_amount } => {
                if let Some(min) = min_amount {
                    write!(f, "Input amount is too small (minimum {min})")
                } else {
                    write!(f, "Input amount is too small")
                }
            }
            Self::InvalidRoute => write!(f, "Invalid route or route data"),
            Self::ComputeQuoteError(msg) => write!(f, "{msg}"),
            Self::TransactionError(msg) => write!(f, "Transaction error: {}", msg),
            Self::NoQuoteAvailable => write!(f, "No quote available"),
            Self::Offline => write!(f, "Network offline"),
        }
    }
}

impl std::error::Error for SwapperError {}

impl SwapperError {
    pub fn compute_quote_error(error: impl std::fmt::Display) -> Self {
        Self::ComputeQuoteError(error.to_string())
    }

    pub fn map_min_amount(self, map: impl FnOnce(&str) -> Option<String>) -> Self {
        match self {
            Self::InputAmountError { min_amount: Some(min_amount) } => Self::InputAmountError { min_amount: map(&min_amount) },
            other => other,
        }
    }

    pub fn transaction_error(error: impl std::fmt::Display) -> Self {
        Self::TransactionError(error.to_string())
    }

    pub fn combined(errors: Vec<SwapperError>) -> Self {
        if !errors.is_empty() && errors.iter().all(|error| *error == SwapperError::Offline) {
            return SwapperError::Offline;
        }
        let min_amounts = errors
            .into_iter()
            .filter_map(|error| match error {
                SwapperError::InputAmountError { min_amount } => Some(min_amount.and_then(|amount| amount.parse::<BigInt>().ok())),
                _ => None,
            })
            .collect::<Vec<_>>();
        if min_amounts.is_empty() {
            return SwapperError::NoQuoteAvailable;
        }
        let min_amount = min_amounts.into_iter().collect::<Option<Vec<BigInt>>>().and_then(|amounts| amounts.into_iter().min()).map(|amount| amount.to_string());
        SwapperError::InputAmountError { min_amount }
    }
}

pub(crate) fn is_reverted(response: &JsonRpcErrorResponse) -> bool {
    response.error.message.starts_with(EXECUTION_REVERTED)
}

pub trait ProviderErrorResponse: DeserializeOwned {
    fn into_swapper_error(self) -> Option<SwapperError>;
}

trait HttpErrorBody {
    fn into_swapper_error(self, status: u16) -> SwapperError;
}

impl HttpErrorBody for Vec<u8> {
    fn into_swapper_error(self, status: u16) -> SwapperError {
        SwapperError::ComputeQuoteError(format!("HTTP error: status {status}"))
    }
}

impl<E: ProviderErrorResponse> HttpErrorBody for Option<E> {
    fn into_swapper_error(self, status: u16) -> SwapperError {
        self.and_then(E::into_swapper_error).unwrap_or_else(|| Vec::new().into_swapper_error(status))
    }
}

impl From<AlienError> for SwapperError {
    fn from(err: AlienError) -> Self {
        match err {
            AlienError::RequestError { msg } => Self::ComputeQuoteError(msg),
            AlienError::ResponseError { msg } => Self::ComputeQuoteError(msg),
            AlienError::Http { status, .. } => Self::ComputeQuoteError(format!("HTTP error: status {}", status)),
            AlienError::Offline => Self::Offline,
        }
    }
}

impl From<JsonRpcError> for SwapperError {
    fn from(err: JsonRpcError) -> Self {
        Self::ComputeQuoteError(format!("JSON RPC error: {err}"))
    }
}

impl<B: HttpErrorBody> From<ClientError<B>> for SwapperError {
    fn from(error: ClientError<B>) -> Self {
        match error {
            ClientError::Network(message) | ClientError::Serialization(message) => Self::ComputeQuoteError(message),
            ClientError::Timeout => Self::ComputeQuoteError("Request timed out".into()),
            ClientError::Response { message, .. } => Self::ComputeQuoteError(message),
            ClientError::Http { status, body } => body.into_swapper_error(status),
        }
    }
}

impl From<alloy_primitives::AddressError> for SwapperError {
    fn from(err: alloy_primitives::AddressError) -> Self {
        Self::ComputeQuoteError(format!("{INVALID_ADDRESS}: {err}"))
    }
}

impl From<alloy_primitives::hex::FromHexError> for SwapperError {
    fn from(err: alloy_primitives::hex::FromHexError) -> Self {
        Self::ComputeQuoteError(format!("{INVALID_ADDRESS}: {err}"))
    }
}

impl From<serde_json::Error> for SwapperError {
    fn from(err: serde_json::Error) -> Self {
        Self::ComputeQuoteError(format!("serde_json::Error: {err}"))
    }
}

impl From<gem_ton::tvm::TvmError> for SwapperError {
    fn from(err: gem_ton::tvm::TvmError) -> Self {
        Self::ComputeQuoteError(format!("TVM error: {err}"))
    }
}

impl From<gem_solana::SolanaError> for SwapperError {
    fn from(err: gem_solana::SolanaError) -> Self {
        Self::ComputeQuoteError(format!("Solana error: {err}"))
    }
}

impl From<primitives::AddressError> for SwapperError {
    fn from(err: primitives::AddressError) -> Self {
        Self::ComputeQuoteError(format!("{INVALID_ADDRESS}: {err}"))
    }
}

impl From<gem_crypto::CryptoError> for SwapperError {
    fn from(err: gem_crypto::CryptoError) -> Self {
        Self::transaction_error(err)
    }
}

impl From<primitives::HexError> for SwapperError {
    fn from(err: primitives::HexError) -> Self {
        Self::ComputeQuoteError(err.to_string())
    }
}

impl From<alloy_sol_types::Error> for SwapperError {
    fn from(err: alloy_sol_types::Error) -> Self {
        Self::ComputeQuoteError(format!("AlloyError: {err}"))
    }
}

impl From<alloy_primitives::ruint::ParseError> for SwapperError {
    fn from(err: alloy_primitives::ruint::ParseError) -> Self {
        Self::ComputeQuoteError(format!("{}: {err}", INVALID_AMOUNT))
    }
}

impl From<std::num::ParseIntError> for SwapperError {
    fn from(err: std::num::ParseIntError) -> Self {
        Self::ComputeQuoteError(format!("{}: {err}", INVALID_AMOUNT))
    }
}

impl From<num_bigint::ParseBigIntError> for SwapperError {
    fn from(err: num_bigint::ParseBigIntError) -> Self {
        Self::ComputeQuoteError(format!("{}: {err}", INVALID_AMOUNT))
    }
}

impl From<number_formatter::NumberFormatterError> for SwapperError {
    fn from(err: number_formatter::NumberFormatterError) -> Self {
        Self::ComputeQuoteError(format!("{}: {err}", INVALID_AMOUNT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_solana_error_mapping() {
        assert_eq!(SwapperError::from(gem_solana::SolanaError::InvalidMessage), SwapperError::ComputeQuoteError("Solana error: Invalid message".to_string()));
    }

    #[test]
    fn test_combined_names_the_lowest_known_minimum_then_offline_then_no_quote() {
        let input = |min_amount: Option<&str>| SwapperError::InputAmountError { min_amount: min_amount.map(str::to_string) };
        let compute = SwapperError::ComputeQuoteError("HTTP error: status 500".into());
        assert_eq!(SwapperError::combined(vec![input(Some("5000000")), input(Some("1264000")), SwapperError::NoQuoteAvailable]), input(Some("1264000")));
        assert_eq!(SwapperError::combined(vec![input(None), input(Some("1264000"))]), input(None));
        assert_eq!(SwapperError::combined(vec![SwapperError::NoQuoteAvailable, compute]), SwapperError::NoQuoteAvailable);
        assert_eq!(SwapperError::combined(vec![SwapperError::Offline, SwapperError::Offline]), SwapperError::Offline);
        assert_eq!(SwapperError::combined(vec![SwapperError::Offline, SwapperError::NoQuoteAvailable]), SwapperError::NoQuoteAvailable);
    }

    #[test]
    fn test_an_offline_request_stays_offline() {
        assert_eq!(SwapperError::from(AlienError::Offline), SwapperError::Offline);
        assert_eq!(SwapperError::from(AlienError::RequestError { msg: "timeout".to_string() }), SwapperError::ComputeQuoteError("timeout".to_string()));
    }
}
