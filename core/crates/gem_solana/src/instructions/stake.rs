use primitives::decode_hex_literal;

pub const INITIALIZE_DISCRIMINANT: [u8; 4] = decode_hex_literal("00000000");
const AUTHORIZE_DISCRIMINANT: [u8; 4] = decode_hex_literal("01000000");
pub const DELEGATE_STAKE_DISCRIMINANT: [u8; 4] = decode_hex_literal("02000000");
pub const WITHDRAW_DISCRIMINANT: [u8; 4] = decode_hex_literal("04000000");
pub const DEACTIVATE_DISCRIMINANT: [u8; 4] = decode_hex_literal("05000000");
const AUTHORIZE_WITH_SEED_DISCRIMINANT: [u8; 4] = decode_hex_literal("08000000");
const AUTHORIZE_CHECKED_DISCRIMINANT: [u8; 4] = decode_hex_literal("0a000000");
const AUTHORIZE_CHECKED_WITH_SEED_DISCRIMINANT: [u8; 4] = decode_hex_literal("0b000000");

pub fn grants_authority_data(data: &[u8]) -> bool {
    matches!(
        data.first_chunk::<4>(),
        Some(&(AUTHORIZE_DISCRIMINANT | AUTHORIZE_WITH_SEED_DISCRIMINANT | AUTHORIZE_CHECKED_DISCRIMINANT | AUTHORIZE_CHECKED_WITH_SEED_DISCRIMINANT))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grants_authority_data() {
        for discriminant in [1, 8, 10, 11] {
            assert!(grants_authority_data(&[discriminant, 0, 0, 0, 9]));
        }
        assert!(!grants_authority_data(&DEACTIVATE_DISCRIMINANT), "deactivating hands nothing over");
    }
}
