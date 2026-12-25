use primitives::decode_hex_literal;

use crate::{
    instructions::program_ids::system_program,
    types::{AccountMeta, Instruction, Pubkey},
};

const CREATE_ACCOUNT_DISCRIMINANT: [u8; 4] = decode_hex_literal("00000000");
pub const CREATE_ACCOUNT_WITH_SEED_DISCRIMINANT: [u8; 4] = decode_hex_literal("03000000");
pub const CREATED_ACCOUNT_POSITION: usize = 1;
const TRANSFER_DISCRIMINANT: [u8; 4] = decode_hex_literal("02000000");
pub const ADVANCE_NONCE_ACCOUNT_DISCRIMINANT: [u8; 4] = decode_hex_literal("04000000");
const ASSIGN_DISCRIMINANT: [u8; 4] = decode_hex_literal("01000000");
const AUTHORIZE_NONCE_ACCOUNT_DISCRIMINANT: [u8; 4] = decode_hex_literal("07000000");
const ASSIGN_WITH_SEED_DISCRIMINANT: [u8; 4] = decode_hex_literal("0a000000");
const CREATE_ACCOUNT_ALLOW_PREFUND_DISCRIMINANT: [u8; 4] = decode_hex_literal("0d000000");

pub fn grants_authority_data(data: &[u8]) -> bool {
    [ASSIGN_DISCRIMINANT, AUTHORIZE_NONCE_ACCOUNT_DISCRIMINANT, ASSIGN_WITH_SEED_DISCRIMINANT]
        .iter()
        .any(|discriminant| data.get(..4) == Some(discriminant.as_slice()))
}

pub fn assigned_account_position(data: &[u8]) -> Option<usize> {
    match *data.first_chunk::<4>()? {
        ASSIGN_DISCRIMINANT | CREATE_ACCOUNT_ALLOW_PREFUND_DISCRIMINANT => Some(0),
        CREATE_ACCOUNT_DISCRIMINANT => Some(CREATED_ACCOUNT_POSITION),
        _ => None,
    }
}

pub fn is_advance_nonce_account_data(data: &[u8]) -> bool {
    data.get(..4) == Some(ADVANCE_NONCE_ACCOUNT_DISCRIMINANT.as_slice())
}

pub fn transfer_lamports(data: &[u8]) -> Option<u64> {
    let (discriminant, lamports) = data.split_first_chunk::<4>()?;
    if *discriminant != TRANSFER_DISCRIMINANT {
        return None;
    }
    Some(u64::from_le_bytes(*lamports.first_chunk::<8>()?))
}

pub fn created_account_lamports(data: &[u8]) -> Option<u64> {
    let (discriminant, arguments) = data.split_first_chunk::<4>()?;
    let lamports = match *discriminant {
        CREATE_ACCOUNT_DISCRIMINANT => arguments,
        CREATE_ACCOUNT_WITH_SEED_DISCRIMINANT => {
            let (seed_len, seed) = arguments.get(size_of::<Pubkey>()..)?.split_first_chunk::<8>()?;
            seed.get(usize::try_from(u64::from_le_bytes(*seed_len)).ok()?..)?
        }
        _ => return None,
    };
    Some(u64::from_le_bytes(*lamports.first_chunk::<8>()?))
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
    fn test_grants_authority_data() {
        assert!(grants_authority_data(&ASSIGN_DISCRIMINANT));
        assert!(grants_authority_data(&AUTHORIZE_NONCE_ACCOUNT_DISCRIMINANT));
        assert!(grants_authority_data(&ASSIGN_WITH_SEED_DISCRIMINANT));
        assert!(!grants_authority_data(&TRANSFER_DISCRIMINANT), "a transfer hands nothing over");
    }

    #[test]
    fn test_transfer_wire_format() {
        let from = Pubkey::new([1; 32]);
        let to = Pubkey::new([2; 32]);
        let instruction = transfer(&from, &to, 1_000_000);

        assert_eq!(instruction.program_id, system_program());
        assert_eq!(instruction.accounts, vec![AccountMeta::new_signer_writable(from), AccountMeta::new_writable(to)]);
        assert_eq!(instruction.data, hex::decode("0200000040420f0000000000").unwrap());
    }

    #[test]
    fn test_created_account_lamports() {
        let create = hex::decode("0000000034e12e0600000000c800000000000000").unwrap();
        let with_seed = [CREATE_ACCOUNT_WITH_SEED_DISCRIMINANT.as_slice(), &[1; 32], &3u64.to_le_bytes(), b"abc", &103_735_604u64.to_le_bytes()].concat();

        assert_eq!(created_account_lamports(&create), Some(103_735_604));
        assert_eq!(created_account_lamports(&with_seed), Some(103_735_604));
        assert_eq!(created_account_lamports(&with_seed[..with_seed.len() - 1]), None);
        assert_eq!(created_account_lamports(&[CREATE_ACCOUNT_WITH_SEED_DISCRIMINANT.as_slice(), &[1; 32], &u64::MAX.to_le_bytes()].concat()), None);
        assert_eq!(created_account_lamports(&TRANSFER_DISCRIMINANT), None);
    }
}
