use primitives::decode_hex_literal;

pub const INITIALIZE_DISCRIMINANT: [u8; 4] = decode_hex_literal("00000000");
pub const DELEGATE_STAKE_DISCRIMINANT: [u8; 4] = decode_hex_literal("02000000");
pub const WITHDRAW_DISCRIMINANT: [u8; 4] = decode_hex_literal("04000000");
pub const DEACTIVATE_DISCRIMINANT: [u8; 4] = decode_hex_literal("05000000");

pub fn withdraw_lamports(data: &[u8]) -> Option<u64> {
    let lamports = data.strip_prefix(&WITHDRAW_DISCRIMINANT)?;
    Some(u64::from_le_bytes(*lamports.first_chunk::<8>()?))
}
