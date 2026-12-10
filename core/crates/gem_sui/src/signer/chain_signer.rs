use primitives::{ChainSigner, SignerError, SignerInput, TransactionInputType, TransactionLoadMetadata, decode_hex, stake_type::StakeType};

use super::{keys::SuiSigningKey, signature::sign_personal_message};

#[derive(Default)]
pub struct SuiChainSigner;

impl ChainSigner for SuiChainSigner {
    fn sign_transfer(&self, input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
        sign_from_metadata(input, private_key)
    }

    fn sign_token_transfer(&self, input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
        sign_from_metadata(input, private_key)
    }

    fn sign_swap(&self, input: &SignerInput, private_key: &[u8]) -> Result<Vec<String>, SignerError> {
        sign_from_metadata(input, private_key).map(|signature| vec![signature])
    }

    fn sign_stake(&self, input: &SignerInput, private_key: &[u8]) -> Result<Vec<String>, SignerError> {
        match &input.input_type {
            TransactionInputType::Stake { stake_type, .. } => match stake_type {
                StakeType::Stake(_) | StakeType::Unstake(_) => {}
                StakeType::Redelegate(_) | StakeType::Rewards(_) | StakeType::Withdraw(_) => {
                    return Err(SignerError::SigningError("Sui signer does not support this staking operation yet".to_string()));
                }
                StakeType::Freeze(_) | StakeType::Unfreeze(_) => return Err(SignerError::InvalidInput("Sui does not support freeze operations".to_string())),
            },
            _ => return Err(SignerError::InvalidInput("Expected stake transaction".to_string())),
        }
        sign_from_metadata(input, private_key).map(|signature| vec![signature])
    }

    fn sign_data(&self, input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
        sign_from_metadata(input, private_key)
    }

    fn sign_message(&self, message: &[u8], private_key: &[u8]) -> Result<String, SignerError> {
        sign_personal_message(message, private_key)
    }
}

fn sign_from_metadata(input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
    let TransactionLoadMetadata::Sui { message_bytes, signers } = &input.metadata else {
        return Err(SignerError::invalid_input("Missing Sui transaction metadata"));
    };
    let (prefix, digest_hex) = message_bytes.split_once('_').ok_or_else(|| SignerError::InvalidInput("Invalid Sui digest payload".to_string()))?;

    let digest = decode_hex(digest_hex).map_err(|_| SignerError::InvalidInput("Invalid digest hex for Sui transaction".to_string()))?;

    let signature = SuiSigningKey::new(private_key)?.for_signers(signers)?.sign(&digest)?;

    Ok(format!("{prefix}_{signature}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signer::testkit::{
        ED25519_ADDRESS, ED25519_SIGNATURE, ML_DSA_65_ADDRESS, ml_dsa_65_public_key, ml_dsa_65_signs_transfer, private_key, recovery_phrase_signing_key, sdk_ml_dsa_65_signature, transfer_input, transfer_message_bytes,
    };

    fn signed(signature: &str) -> String {
        let (transaction, _) = transfer_message_bytes().split_once('_').unwrap();
        format!("{transaction}_{signature}")
    }

    #[test]
    fn test_sign_transfer() {
        let recovery_phrase = recovery_phrase_signing_key();

        assert_eq!(SuiChainSigner.sign_transfer(&transfer_input(&[ED25519_ADDRESS]), &private_key()).unwrap(), signed(ED25519_SIGNATURE));
        assert_eq!(SuiChainSigner.sign_transfer(&transfer_input(&[ED25519_ADDRESS]), &recovery_phrase).unwrap(), signed(ED25519_SIGNATURE));
        assert_eq!(SuiChainSigner.sign_transfer(&transfer_input(&[ED25519_ADDRESS, ML_DSA_65_ADDRESS]), &recovery_phrase).unwrap(), signed(ED25519_SIGNATURE));
    }

    #[test]
    fn test_sign_transfer_ml_dsa_65() {
        let input = transfer_input(&[ML_DSA_65_ADDRESS]);

        let transfer = SuiChainSigner.sign_transfer(&input, &recovery_phrase_signing_key()).unwrap();
        let signature = transfer.strip_prefix(&signed("")).unwrap();

        assert_eq!(ml_dsa_65_public_key(signature), ml_dsa_65_public_key(sdk_ml_dsa_65_signature()));
        assert!(ml_dsa_65_signs_transfer(signature));
        assert!(ml_dsa_65_signs_transfer(sdk_ml_dsa_65_signature()));
        assert_ne!(SuiChainSigner.sign_transfer(&input, &recovery_phrase_signing_key()).unwrap(), transfer);
        assert_eq!(
            SuiChainSigner.sign_transfer(&input, &private_key()).unwrap_err(),
            SignerError::invalid_input("Sui address needs a signer this wallet does not have")
        );
    }

    #[test]
    fn test_sign_message_with_recovery_phrase_key() {
        let message = b"Hello, world!";

        assert_eq!(SuiChainSigner.sign_message(message, &recovery_phrase_signing_key()).unwrap(), SuiChainSigner.sign_message(message, &private_key()).unwrap());
    }
}
