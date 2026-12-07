use crate::GemstoneError;
use crate::alien::AlienError;
use crate::api::GemApiError;
use crate::gateway::GatewayError;
use crate::services::wallet::error::GemWalletImportError;
use gem_spark::LightningError;
use crate::services::wallet_connect::error::GemWalletConnectError;
use primitives::{Account, Chain, Wallet};

#[derive(Debug, Clone, PartialEq, uniffi::Error)]
pub enum GemServiceError {
    Api { msg: String },
    Gateway { msg: String },
    Store { msg: String },
    Core { msg: String },
    Platform { msg: String },
    InvalidInput { msg: String },
    NotFound { msg: String },
    Unsupported { msg: String },
    NoAccountForChain { chain: Chain },
    Offline,
    WalletImport { error: GemWalletImportError },
    WalletConnect { error: GemWalletConnectError },
    Cancelled,
    Expired,
}

pub fn required_account(wallet: &Wallet, chain: Chain) -> Result<Account, GemServiceError> {
    wallet.account(chain).cloned().ok_or(GemServiceError::NoAccountForChain { chain })
}

impl std::fmt::Display for GemServiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Api { msg } | Self::Gateway { msg } | Self::Store { msg } | Self::Core { msg } | Self::Platform { msg } | Self::InvalidInput { msg } | Self::NotFound { msg } | Self::Unsupported { msg } => write!(f, "{msg}"),
            Self::NoAccountForChain { chain } => write!(f, "wallet has no {chain} account"),
            Self::Offline => write!(f, "network offline"),
            Self::WalletImport { error } => write!(f, "{error}"),
            Self::WalletConnect { error } => write!(f, "{error}"),
            Self::Cancelled => write!(f, "cancelled"),
            Self::Expired => write!(f, "expired"),
        }
    }
}

impl std::error::Error for GemServiceError {}

impl From<uniffi::UnexpectedUniFFICallbackError> for GemServiceError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { msg: error.reason }
    }
}

impl From<GemApiError> for GemServiceError {
    fn from(error: GemApiError) -> Self {
        match error {
            GemApiError::Network { msg } if msg.contains(&AlienError::Offline.to_string()) => Self::Offline,
            GemApiError::Http { status, .. } | GemApiError::Response { status, .. } if status >= 500 => Self::Api { msg: String::new() },
            error => Self::Api { msg: error.to_string() },
        }
    }
}

impl From<LightningError> for GemServiceError {
    fn from(error: LightningError) -> Self {
        Self::core(error)
    }
}

impl From<GatewayError> for GemServiceError {
    fn from(error: GatewayError) -> Self {
        match error {
            GatewayError::Offline => Self::Offline,
            error => Self::Gateway { msg: error.to_string() },
        }
    }
}

impl GemServiceError {
    pub(crate) fn core(error: impl std::fmt::Display) -> Self {
        Self::Core { msg: error.to_string() }
    }
}

impl From<GemstoneError> for GemServiceError {
    fn from(error: GemstoneError) -> Self {
        Self::core(error)
    }
}
