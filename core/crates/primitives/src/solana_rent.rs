const ACCOUNT_STORAGE_OVERHEAD: u64 = 128;
const LAMPORTS_PER_BYTE: u64 = 2_575;
const LAMPORTS_PER_BYTE_UNTIL_SLOT: [(u64, u64); 3] = [(444_096_000, 6_960), (446_256_000, 6_333), (479_520_000, 5_080)];

pub const SOLANA_MINIMUM_ACCOUNT_BALANCE: u64 = rent_exempt_minimum(0);

pub const fn rent_exempt_minimum(space: u64) -> u64 {
    (ACCOUNT_STORAGE_OVERHEAD + space) * LAMPORTS_PER_BYTE
}

pub fn rent_exempt_minimum_at_slot(space: u64, slot: u64) -> u64 {
    let lamports_per_byte = LAMPORTS_PER_BYTE_UNTIL_SLOT.iter().find(|(until_slot, _)| slot < *until_slot).map_or(LAMPORTS_PER_BYTE, |(_, rate)| *rate);
    (ACCOUNT_STORAGE_OVERHEAD + space) * lamports_per_byte
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rent_exempt_minimum() {
        assert_eq!([0, 137, 165, 170, 187, 200].map(rent_exempt_minimum), [329_600, 682_375, 754_475, 767_350, 811_125, 844_600]);
    }

    #[test]
    fn test_rent_exempt_minimum_at_slot() {
        let stake_rent = |slot| rent_exempt_minimum_at_slot(200, slot);
        assert_eq!(stake_rent(359_417_256), 2_282_880);
        assert_eq!(stake_rent(444_096_000), 2_077_224);
        assert_eq!(stake_rent(479_519_999), 1_666_240);
        assert_eq!(stake_rent(479_520_000), 844_600);
    }
}
