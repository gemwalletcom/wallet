use super::keys::NearPublicKey;
use super::models::{NearAction, NearTransaction};

const FUNCTION_CALL_ACTION: u8 = 2;
const TRANSFER_ACTION: u8 = 3;
const ADD_KEY_ACTION: u8 = 5;
const DELETE_KEY_ACTION: u8 = 6;
const FULL_ACCESS_PERMISSION: u8 = 1;

pub(super) fn encode_transaction(transaction: &NearTransaction, public_key: &NearPublicKey) -> Vec<u8> {
    let mut buffer = Vec::with_capacity(192);
    write_bytes(&mut buffer, transaction.signer_id.as_bytes());
    public_key.encode(&mut buffer);
    buffer.extend_from_slice(&transaction.nonce.to_le_bytes());
    write_bytes(&mut buffer, transaction.receiver_id.as_bytes());
    buffer.extend_from_slice(&transaction.block_hash);
    buffer.extend_from_slice(&(transaction.actions.len() as u32).to_le_bytes());

    for action in &transaction.actions {
        match action {
            NearAction::Transfer { deposit } => {
                buffer.push(TRANSFER_ACTION);
                buffer.extend_from_slice(&deposit.to_le_bytes());
            }
            NearAction::FunctionCall { method_name, args, gas, deposit } => {
                buffer.push(FUNCTION_CALL_ACTION);
                write_bytes(&mut buffer, method_name.as_bytes());
                write_bytes(&mut buffer, args);
                buffer.extend_from_slice(&gas.to_le_bytes());
                buffer.extend_from_slice(&deposit.to_le_bytes());
            }
            NearAction::AddFullAccessKey { public_key } => {
                buffer.push(ADD_KEY_ACTION);
                public_key.encode(&mut buffer);
                buffer.extend_from_slice(&0u64.to_le_bytes());
                buffer.push(FULL_ACCESS_PERMISSION);
            }
            NearAction::DeleteKey { public_key } => {
                buffer.push(DELETE_KEY_ACTION);
                public_key.encode(&mut buffer);
            }
        }
    }
    buffer
}

fn write_bytes(buffer: &mut Vec<u8>, value: &[u8]) {
    buffer.extend_from_slice(&(value.len() as u32).to_le_bytes());
    buffer.extend_from_slice(value);
}
