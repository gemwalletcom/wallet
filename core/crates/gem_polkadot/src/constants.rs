pub const TRANSACTION_TYPE_TRANSFER_KEEP_ALIVE: &str = "transferKeepAlive";
pub const TRANSACTION_TYPE_TRANSFER_ALLOW_DEATH: &str = "transferAllowDeath";
pub const UTILITY_PALLET: &str = "utility";
pub const BATCH_ITEM_SUCCESS_EVENT: &str = "ItemCompleted";
pub const BATCH_ITEM_FAILURE_EVENT: &str = "ItemFailed";
#[cfg(feature = "rpc")]
pub(crate) const TRANSACTION_FEE_ESTIMATE: u64 = 150_000_000;
