use gem_encoding::decode_base58;
use num_traits::ToPrimitive;
use primitives::{FeeOption, SignerError, SignerInput, TransactionLoadMetadata};
use serde::Serialize;

use super::keys::{NearPublicKey, NearSigningKey};
use crate::constants::{FUNGIBLE_TOKEN_FUNCTION_CALL_GAS, FUNGIBLE_TOKEN_TRANSFER_DEPOSIT};

#[derive(Serialize)]
struct FungibleTokenTransferArgs<'a> {
    receiver_id: &'a str,
    amount: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    memo: Option<&'a str>,
}

#[derive(Serialize)]
struct StorageDepositArgs<'a> {
    account_id: &'a str,
    registration_only: bool,
}

pub(super) struct NearTransaction {
    pub(super) signer_id: String,
    pub(super) receiver_id: String,
    pub(super) nonce: u64,
    pub(super) block_hash: [u8; 32],
    pub(super) access_key: String,
    pub(super) actions: Vec<NearAction>,
}

pub(super) enum NearAction {
    Transfer { deposit: u128 },
    FunctionCall { method_name: &'static str, args: Vec<u8>, gas: u64, deposit: u128 },
    AddFullAccessKey { public_key: NearPublicKey },
    DeleteKey { public_key: NearPublicKey },
}

impl NearTransaction {
    pub(super) fn from_transfer_input(input: &SignerInput) -> Result<Self, SignerError> {
        let deposit = input.value.to_u128().ok_or_else(|| SignerError::invalid_input("NEAR amount is too large"))?;
        Self::new(input, input.destination_address.clone(), vec![NearAction::Transfer { deposit }])
    }

    pub(super) fn from_token_transfer_input(input: &SignerInput) -> Result<Self, SignerError> {
        let token_id = input.input_type.get_asset().id.get_token_id()?.clone();

        let mut actions = Vec::new();
        if let Some(deposit) = input.fee.options.get(&FeeOption::TokenAccountCreation) {
            let deposit: u128 = deposit.try_into().map_err(|_| SignerError::invalid_input("invalid NEAR token account creation deposit"))?;
            let args = serde_json::to_vec(&StorageDepositArgs {
                account_id: &input.destination_address,
                registration_only: true,
            })
            .map_err(SignerError::from_display)?;
            actions.push(NearAction::FunctionCall {
                method_name: "storage_deposit",
                args,
                gas: FUNGIBLE_TOKEN_FUNCTION_CALL_GAS,
                deposit,
            });
        }

        let args = serde_json::to_vec(&FungibleTokenTransferArgs {
            receiver_id: &input.destination_address,
            amount: &input.value.to_string(),
            memo: input.get_memo(),
        })
        .map_err(SignerError::from_display)?;
        actions.push(NearAction::FunctionCall {
            method_name: "ft_transfer",
            args,
            gas: FUNGIBLE_TOKEN_FUNCTION_CALL_GAS,
            deposit: FUNGIBLE_TOKEN_TRANSFER_DEPOSIT,
        });

        Self::new(input, token_id, actions)
    }

    pub(super) fn from_account_upgrade_input(input: &SignerInput, private_key: &[u8]) -> Result<Self, SignerError> {
        let signing_key = NearSigningKey::new(private_key)?;
        let ed25519 = signing_key.ed25519()?.public_key();
        let ed25519_access_key = ed25519.access_key();
        let ml_dsa_65 = signing_key.ml_dsa_65().ok_or_else(|| SignerError::invalid_input("NEAR account upgrade needs the wallet's recovery phrase"))?;
        let actions = vec![NearAction::AddFullAccessKey { public_key: ml_dsa_65.public_key() }, NearAction::DeleteKey { public_key: ed25519 }];
        let transaction = Self::new(input, input.sender_address.clone(), actions)?;
        if transaction.access_key != ed25519_access_key {
            return Err(SignerError::invalid_input("NEAR account is already upgraded"));
        }
        Ok(transaction)
    }

    fn new(input: &SignerInput, receiver_id: String, actions: Vec<NearAction>) -> Result<Self, SignerError> {
        let block_hash = decode_base58(input.metadata.get_block_hash()?)
            .map_err(|error| SignerError::invalid_input(format!("invalid NEAR block hash: {error}")))?
            .try_into()
            .map_err(|_| SignerError::invalid_input("NEAR block hash must be 32 bytes"))?;

        let TransactionLoadMetadata::Near { public_key, .. } = &input.metadata else {
            return Err(SignerError::invalid_input("NEAR transaction requires NEAR metadata"));
        };

        Ok(Self {
            signer_id: input.sender_address.clone(),
            receiver_id,
            nonce: input.metadata.get_sequence()?,
            block_hash,
            access_key: public_key.clone(),
            actions,
        })
    }
}
