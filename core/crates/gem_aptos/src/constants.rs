pub const APTOS_NATIVE_COIN: &str = "0x1::aptos_coin::AptosCoin";
pub const APTOS_NATIVE_METADATA_ADDRESS: &str = "0xa";
pub const APTOS_TRANSFER_FUNCTION: &str = "0x1::aptos_account::transfer";
pub const FUNGIBLE_TRANSFER_FUNCTION: &str = "0x1::primary_fungible_store::transfer";
pub const FUNGIBLE_BATCH_TRANSFER_FUNCTION: &str = "0x1::aptos_account::batch_transfer_fungible_assets";
pub const OBJECT_CORE_TYPE: &str = "0x1::object::ObjectCore";
pub const ENTRY_FUNCTION_PAYLOAD_TYPE: &str = "entry_function_payload";
pub const NO_ACCOUNT_SIGNATURE_TYPE: &str = "no_account_signature";
pub const FEE_PAYER_SIGNATURE_TYPE: &str = "fee_payer_signature";
pub const SIMULATION_FEE_PAYER_ADDRESS: &str = "0x0";
pub const SIMULATION_MAX_GAS_AMOUNT: u64 = 2_000_000;
pub const DEFAULT_MAX_GAS_AMOUNT: u64 = 1500;
pub const DEFAULT_SWAP_MAX_GAS_AMOUNT: u64 = 30000;
pub const TRANSFER_GAS_UNITS: u64 = 63;
pub const TOKEN_TRANSFER_GAS_UNITS: u64 = 153;
pub const SWAP_GAS_UNITS: u64 = 700;
pub const GAS_LIMIT_MULTIPLIER: u64 = 120;
pub const ACCOUNT_RESOURCE_TYPE: &str = "0x1::account::Account";
pub const GAS_SCHEDULE_RESOURCE_TYPE: &str = "0x1::gas_schedule::GasScheduleV2";
pub const FEATURES_RESOURCE_TYPE: &str = "0x1::features::Features";
pub const STORAGE_FEE_PER_STATE_SLOT_KEY: &str = "txn.storage_fee_per_state_slot";
pub const STORAGE_FEE_PER_STATE_BYTE_KEY: &str = "txn.storage_fee_per_state_byte";
pub const NEW_ACCOUNTS_DEFAULT_TO_FA_STORE_FEATURE: u64 = 90;
pub const DEFAULT_ACCOUNT_RESOURCE_FEATURE: u64 = 91;
// A sender without 0x1::account::Account must offer gas worth these units plus the fee for creating it, or the node rejects the
// transaction with MAX_GAS_UNITS_BELOW_MIN_TRANSACTION_GAS_UNITS: aptos-vm gas.rs check_gas and space_pricing.rs.
pub const ACCOUNT_CREATION_GAS_UNITS: u64 = 10;
pub const ACCOUNT_RESOURCE_BYTES_OVER_ESTIMATE: u64 = 300;
pub const TRANSACTIONS_PAGE_LIMIT: u64 = 100;
pub const BLOCK_METADATA_TRANSACTION_TYPE: &str = "block_metadata_transaction";

pub const STAKE_WITHDRAW_EVENT: &str = "0x1::coin::WithdrawEvent";
pub const STAKE_DEPOSIT_EVENT: &str = "0x1::coin::DepositEvent";

pub const FUNGIBLE_ASSET_WITHDRAW_EVENT: &str = "0x1::fungible_asset::Withdraw";
pub const FUNGIBLE_ASSET_DEPOSIT_EVENT: &str = "0x1::fungible_asset::Deposit";

pub const DELEGATION_POOL_ADD_STAKE_FUNCTION: &str = "0x1::delegation_pool::add_stake";
pub const DELEGATION_POOL_UNLOCK_FUNCTION: &str = "0x1::delegation_pool::unlock";
pub const DELEGATION_POOL_WITHDRAW_FUNCTION: &str = "0x1::delegation_pool::withdraw";
pub const DELEGATION_POOL_GET_STAKE_FUNCTION: &str = "0x1::delegation_pool::get_stake";
pub const DELEGATION_POOL_OPERATOR_COMMISSION_FUNCTION: &str = "0x1::delegation_pool::operator_commission_percentage";
pub const STAKE_GET_LOCKUP_SECS_FUNCTION: &str = "0x1::stake::get_lockup_secs";
pub const STAKING_CONFIG_REWARD_RATE_FUNCTION: &str = "0x1::staking_config::reward_rate";

pub const HYPERION_CONTRACT: &str = "0x8b4a2c4bb53857c718a04c020b98f8c2e1f99a68b0f57389a8bf5434cd22e05c";
pub const VM_STATUS_ABORTED: u64 = 4016;
pub const HYPERION_PARTNER_SWAP_FUNCTION: &str = "0x8b4a2c4bb53857c718a04c020b98f8c2e1f99a68b0f57389a8bf5434cd22e05c::partnership::partner_swap";
pub const HYPERION_THIRD_PARTY_SWAP_EVENT: &str = "0x8b4a2c4bb53857c718a04c020b98f8c2e1f99a68b0f57389a8bf5434cd22e05c::partnership::ThirdPartySwapEvent";
pub const HYPERION_POOL_SWAP_EVENTS: [&str; 3] = [
    "0x8b4a2c4bb53857c718a04c020b98f8c2e1f99a68b0f57389a8bf5434cd22e05c::pool_v3::SwapEvent",
    "0x8b4a2c4bb53857c718a04c020b98f8c2e1f99a68b0f57389a8bf5434cd22e05c::pool_v3::SwapEventV2",
    "0x8b4a2c4bb53857c718a04c020b98f8c2e1f99a68b0f57389a8bf5434cd22e05c::pool_v3::SwapEventV3",
];

pub const DELEGATION_POOL_ADD_STAKE_EVENT: &str = "0x1::delegation_pool::AddStake";
pub const DELEGATION_POOL_UNLOCK_STAKE_EVENT: &str = "0x1::delegation_pool::UnlockStake";
pub const DELEGATION_POOL_WITHDRAW_STAKE_EVENT: &str = "0x1::delegation_pool::WithdrawStake";

pub const KNOWN_VALIDATOR_POOL: &str = "0xdb5247f859ce63dbe8940cf8773be722a60dcc594a8be9aca4b76abceb251b8e";
