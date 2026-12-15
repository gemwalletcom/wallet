use strum::Display;

use crate::services::error::GemServiceError;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error, Display)]
pub enum GemWalletImportError {
    #[strum(to_string = "invalid secret phrase")]
    InvalidSecretPhrase,
    #[strum(to_string = "invalid secret phrase words")]
    InvalidSecretPhraseWords { words: Vec<String> },
    #[strum(to_string = "invalid private key")]
    InvalidPrivateKey,
    #[strum(to_string = "invalid address")]
    InvalidAddress,
    #[strum(to_string = "import requires a chain")]
    MissingChain,
}

impl std::error::Error for GemWalletImportError {}

impl From<GemWalletImportError> for GemServiceError {
    fn from(error: GemWalletImportError) -> Self {
        Self::WalletImport { error }
    }
}
