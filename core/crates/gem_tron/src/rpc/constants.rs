use primitives::contract_constants::TRON_BLACK_HOLE_ADDRESS;

pub const NAME_SELECTOR: &str = "name()";
pub const SYMBOL_SELECTOR: &str = "symbol()";
pub const DECIMALS_SELECTOR: &str = "decimals()";
pub const DEFAULT_OWNER_ADDRESS: &str = TRON_BLACK_HOLE_ADDRESS;
pub const GENESIS_BLOCK_NUMBER: u64 = 0;
pub const MULTICALL3_CONTRACT: &str = "TEazPvZwDjDtFeJupyo7QunvnrnUjPH8ED";
pub const MULTICALL3_CALLS_LIMIT: usize = 100;

pub const DEFAULT_BANDWIDTH_BYTES: u64 = 300;

pub const GET_ENERGY_FEE: &str = "getEnergyFee";
pub const GET_CREATE_NEW_ACCOUNT_FEE_IN_SYSTEM_CONTRACT: &str = "getCreateNewAccountFeeInSystemContract";
pub const GET_CREATE_ACCOUNT_FEE: &str = "getCreateAccountFee";
pub const GET_TRANSACTION_FEE: &str = "getTransactionFee";
pub const GET_MEMO_FEE: &str = "getMemoFee";
pub const GET_WITNESS_PAY_PER_BLOCK: &str = "getWitnessPayPerBlock";
pub const GET_WITNESS_127_PAY_PER_BLOCK: &str = "getWitness127PayPerBlock";

pub const ERC20_TRANSFER_EVENT_SIGNATURE: &str = "ddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";
