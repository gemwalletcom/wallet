pub const STATIC_BASE_FEE: u64 = 5000;
#[cfg(any(feature = "rpc", feature = "signer"))]
pub(crate) const STAKE_ACCOUNT_SPACE: u64 = 200;
#[cfg(feature = "rpc")]
pub(crate) const STAKE_ACCOUNT_RENT: u64 = primitives::solana_rent::rent_exempt_minimum(STAKE_ACCOUNT_SPACE);
#[cfg(feature = "rpc")]
pub(crate) const DEFAULT_GAS_LIMIT: u32 = 100_000;
pub const DEFAULT_SWAP_GAS_LIMIT: u32 = 420_000;
pub const MAX_COMPUTE_UNIT_LIMIT: u32 = 1_400_000;
