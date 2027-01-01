mod device_signature;
mod http_signature;
mod signature;

pub const AUTHORIZATION_HEADER: &str = "Authorization";
pub const BEARER_PREFIX: &str = "Bearer ";

pub use device_signature::{DeviceAuthPayload, build_device_auth_header, device_auth_message, device_body_hash, device_public_key, parse_device_auth, verify_device_auth, verify_device_signature};
pub use http_signature::{DeviceSignature, DeviceSignatureHeaders, sign_device_request};
pub use signature::{auth_text, is_auth_supported, is_gem_auth_message, sign_auth_message, verify_auth_signature, verify_legacy_auth_signature};
