const LAMPORTS_PER_BYTE: u64 = 2_575;
const ACCOUNT_STORAGE_OVERHEAD: u64 = 128;

pub const SOLANA_MINIMUM_ACCOUNT_BALANCE: u64 = rent_exempt_minimum(0);

pub const fn rent_exempt_minimum(space: u64) -> u64 {
    (ACCOUNT_STORAGE_OVERHEAD + space) * LAMPORTS_PER_BYTE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rent_exempt_minimum() {
        assert_eq!([0, 137, 165, 170, 187, 200].map(rent_exempt_minimum), [329_600, 682_375, 754_475, 767_350, 811_125, 844_600]);
    }
}
