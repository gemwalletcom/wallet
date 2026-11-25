pub mod address;
pub mod address_formatter;
pub mod alien;
pub mod api;
pub mod application;
pub mod auth;
pub mod config;
pub mod constants;
pub mod day_section;
pub mod deeplink;
pub mod device;
pub mod duration_formatter;
pub mod fee;
pub mod formatted_number;
pub mod gateway;
pub mod gem_swapper;
pub mod keystore;
pub mod message;
pub mod mnemonic;
pub mod models;
pub mod network;
pub mod payment;
pub mod percentage;
pub mod perpetual;
pub mod precision;
pub mod price;
pub mod price_alert_formatter;
pub mod record_codec;
pub mod services;
pub mod signer;
pub mod support;
#[cfg(test)]
pub(crate) mod testkit;
pub mod transaction_state;
pub mod transfer_amount;
pub mod url_action;

use alien::AlienError;

uniffi::setup_scaffolding!("gemstone");

#[derive(Debug, PartialEq, Eq, uniffi::Error)]
pub enum GemstoneError {
    AnyError { msg: String },
    SignerError { error: primitives::SignerError, msg: String },
    Cancelled,
}

impl std::fmt::Display for GemstoneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AnyError { msg } | Self::SignerError { msg, .. } => write!(f, "{}", msg),
            Self::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl std::error::Error for GemstoneError {}

impl From<uniffi::UnexpectedUniFFICallbackError> for GemstoneError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::AnyError { msg: error.reason }
    }
}

impl From<Box<dyn std::error::Error + Send + Sync>> for GemstoneError {
    fn from(error: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

impl From<&str> for GemstoneError {
    fn from(error: &str) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

impl From<number_formatter::NumberFormatterError> for GemstoneError {
    fn from(error: number_formatter::NumberFormatterError) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

impl From<String> for GemstoneError {
    fn from(error: String) -> Self {
        Self::AnyError { msg: error }
    }
}

impl From<Box<dyn std::error::Error>> for GemstoneError {
    fn from(error: Box<dyn std::error::Error>) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

impl From<::payment::PaymentDecoderError> for GemstoneError {
    fn from(error: ::payment::PaymentDecoderError) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

impl From<AlienError> for GemstoneError {
    fn from(error: AlienError) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

impl From<primitives::SignerError> for GemstoneError {
    fn from(error: primitives::SignerError) -> Self {
        Self::SignerError { msg: error.to_string(), error }
    }
}

impl From<gem_keystore::KeystoreError> for GemstoneError {
    fn from(error: gem_keystore::KeystoreError) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

impl From<gem_derivation::AccountDerivationError> for GemstoneError {
    fn from(error: gem_derivation::AccountDerivationError) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

impl From<serde_json::Error> for GemstoneError {
    fn from(error: serde_json::Error) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

impl From<std::string::FromUtf8Error> for GemstoneError {
    fn from(error: std::string::FromUtf8Error) -> Self {
        Self::AnyError { msg: error.to_string() }
    }
}

#[cfg(feature = "kotlin-jni")]
extern crate self as gemstone;

#[cfg(feature = "kotlin-jni")]
#[allow(unsafe_op_in_unsafe_fn, clippy::all)]
mod kotlin_jni_scaffolding {
    include!(concat!(env!("OUT_DIR"), "/uniffi_bindgen_kotlin_jni.uniffi.rs"));
}
