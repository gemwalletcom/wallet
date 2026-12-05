use gem_encoding::encode_base64;
use gem_hash::sha2::sha256;
use primitives::SignerError;

use super::{keys::NearKeyPair, models::NearTransaction, serialization::encode_transaction};

pub(super) fn sign(transaction: &NearTransaction, private_key: &[u8]) -> Result<String, SignerError> {
    let key_pair = NearKeyPair::from_access_key(private_key, &transaction.access_key)?;
    let mut transaction_bytes = encode_transaction(transaction, &key_pair.public_key());
    let signature = key_pair.sign(&sha256(&transaction_bytes))?;
    transaction_bytes.extend_from_slice(&signature);
    Ok(encode_base64(&transaction_bytes))
}
