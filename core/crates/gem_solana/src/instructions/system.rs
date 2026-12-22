use primitives::decode_hex_literal;

use crate::{
    instructions::program_ids::system_program,
    types::{AccountMeta, Instruction, Pubkey},
};

const CREATE_ACCOUNT_DISCRIMINANT: [u8; 4] = decode_hex_literal("00000000");
const TRANSFER_DISCRIMINANT: [u8; 4] = decode_hex_literal("02000000");
pub const ADVANCE_NONCE_ACCOUNT_DISCRIMINANT: [u8; 4] = decode_hex_literal("04000000");
const ASSIGN_DISCRIMINANT: [u8; 4] = decode_hex_literal("01000000");
const CREATE_ACCOUNT_ALLOW_PREFUND_DISCRIMINANT: [u8; 4] = decode_hex_literal("0d000000");

pub fn assigned_account_position(data: &[u8]) -> Option<usize> {
    match *data.first_chunk::<4>()? {
        ASSIGN_DISCRIMINANT | CREATE_ACCOUNT_ALLOW_PREFUND_DISCRIMINANT => Some(0),
        CREATE_ACCOUNT_DISCRIMINANT => Some(1),
        _ => None,
    }
}

pub fn is_advance_nonce_account_data(data: &[u8]) -> bool {
    data.get(..4) == Some(ADVANCE_NONCE_ACCOUNT_DISCRIMINANT.as_slice())
}

pub(crate) fn transfer_lamports(data: &[u8]) -> Option<u64> {
    let (discriminant, lamports) = data.split_first_chunk::<4>()?;
    let lamports: [u8; 8] = lamports.try_into().ok()?;
    (*discriminant == TRANSFER_DISCRIMINANT).then_some(u64::from_le_bytes(lamports))
}

pub fn is_advance_nonce_account(instruction: &Instruction) -> bool {
    instruction.program_id == system_program() && is_advance_nonce_account_data(&instruction.data)
}

pub fn transfer(from: &Pubkey, to: &Pubkey, lamports: u64) -> Instruction {
    let mut data = Vec::with_capacity(12);
    data.extend_from_slice(&TRANSFER_DISCRIMINANT);
    data.extend_from_slice(&lamports.to_le_bytes());

    Instruction {
        program_id: system_program(),
        accounts: vec![AccountMeta::new_signer_writable(*from), AccountMeta::new_writable(*to)],
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::hex;

    #[test]
    fn test_transfer_wire_format() {
        let from = Pubkey::new([1; 32]);
        let to = Pubkey::new([2; 32]);
        let instruction = transfer(&from, &to, 1_000_000);

        assert_eq!(instruction.program_id, system_program());
        assert_eq!(instruction.accounts, vec![AccountMeta::new_signer_writable(from), AccountMeta::new_writable(to)]);
        assert_eq!(instruction.data, hex::decode("0200000040420f0000000000").unwrap());
    }
}
