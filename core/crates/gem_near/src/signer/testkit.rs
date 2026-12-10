use gem_encoding::decode_base58;
use primitives::decode_hex;

pub(super) const ML_DSA_ACCESS_KEY: &str = "ml-dsa-65-hash:9vwLPu52AWDLcuTv6NJrTudA6yAfUYQjScU5123i2pkr";

const PRIVATE_KEY: &str = "3hoMW1HvnRLSFCLZnvPzWeoGwtdHzke34B2cTHM8rhcbG3TbuLKtShTv3DvyejnXKXKBiV7YPkLeqUHN1ghnqpFv";
const NEP_649_ML_DSA_65_SEED: &str = "e82fe9d0fd2a6af0798736fc2ed44907faf66d4a7a543499e7f1c04f18a7d3c4";

pub(super) fn ed25519_key_pair() -> Vec<u8> {
    decode_base58(PRIVATE_KEY).unwrap()
}

pub(super) fn private_key() -> Vec<u8> {
    ed25519_key_pair()[..32].to_vec()
}

pub(super) fn recovery_phrase_signing_key() -> Vec<u8> {
    [private_key(), decode_hex(NEP_649_ML_DSA_65_SEED).unwrap()].concat()
}
