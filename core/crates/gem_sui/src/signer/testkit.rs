use mysten_mldsa_native_rs::{PUBLIC_KEY_LENGTH, SIGNATURE_LENGTH, Signature, VerifyingKey};
use primitives::{AssetId, Chain, SignerInput, TransactionFee, TransactionLoadInput, TransactionLoadMetadata, decode_hex};

use crate::types::{SignatureScheme, UserSignature};

pub(super) const ED25519_ADDRESS: &str = "0x21a865f28d24c4ff07525e5dffff61cced9cae5dc6e6b95f817679ece9a0b274";
pub(super) const ML_DSA_65_ADDRESS: &str = "0x752d37fe9398982b16785b078b30e321057addef43ce025f9c0d6b6de8196be7";
pub(super) const OTHER_ADDRESS: &str = "0x93f65b8c16c263343bbf66cf9f8eef69cb1dbc92d13f0c331b0dcaeb76b4aab6";
pub(super) const ED25519_SIGNATURE: &str = "ACpeJ472wjDfh3cUayaH7cuH2UOF5YwBra112MchCPmnleoCVlqvUmN+zDJPozF6H0TKaL9oAc5ZzubMsqRaJwPTaUUhl8KlZIHl4tPovwPeI0n2emMVGVaCIgjCM0re4g==";

const PRIVATE_KEY: &str = "1e9d38b5274152a78dff1a86fa464ceadc1f4238ca2c17060c3c507349424a34";
const ML_DSA_65_SEED: &str = "f6cd7efecdcbbc35bf90e6a041922a3405a8e1d08ee4d890c828eaa608fda3e7";

pub(super) fn private_key() -> Vec<u8> {
    decode_hex(PRIVATE_KEY).unwrap()
}

pub(super) fn recovery_phrase_signing_key() -> Vec<u8> {
    [private_key(), decode_hex(ML_DSA_65_SEED).unwrap()].concat()
}

pub(super) fn transfer_message_bytes() -> &'static str {
    include_str!("../../testdata/transfer_message_bytes.txt").trim()
}

pub(super) fn sdk_ml_dsa_65_signature() -> &'static str {
    include_str!("../../testdata/transfer_signature_ml_dsa_65.txt").trim()
}

pub(super) fn ml_dsa_65_public_key(signature: &str) -> Vec<u8> {
    let signature = UserSignature::from_base64(signature).unwrap();
    assert_eq!(signature.scheme(), SignatureScheme::MlDsa65.flag());
    signature.as_bytes()[1 + SIGNATURE_LENGTH..].to_vec()
}

pub(super) fn ml_dsa_65_signs_transfer(signature: &str) -> bool {
    let (_, digest) = transfer_message_bytes().split_once('_').unwrap();
    ml_dsa_65_signs(&decode_hex(digest).unwrap(), signature)
}

pub(super) fn ml_dsa_65_signs(digest: &[u8], signature: &str) -> bool {
    let signature = UserSignature::from_base64(signature).unwrap();
    let (signature, public_key) = signature.as_bytes()[1..].split_at(SIGNATURE_LENGTH);
    assert_eq!(public_key.len(), PUBLIC_KEY_LENGTH);

    VerifyingKey::from_bytes(public_key).unwrap().verify(digest, &[], &Signature::from_bytes(signature).unwrap()).is_ok()
}

pub(super) fn transfer_input(signers: &[&str]) -> SignerInput {
    SignerInput::new(
        TransactionLoadInput {
            metadata: TransactionLoadMetadata::Sui {
                message_bytes: transfer_message_bytes().to_string(),
                signers: signers.iter().map(ToString::to_string).collect(),
            },
            ..TransactionLoadInput::mock()
        },
        TransactionFee::new_from_fee(0.into(), AssetId::from_chain(Chain::Sui)),
    )
}
