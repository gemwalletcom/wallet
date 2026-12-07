use primitives::chain_cosmos::CosmosChain;

pub const MESSAGE_DELEGATE: &str = "/cosmos.staking.v1beta1.MsgDelegate";
pub const MESSAGE_UNDELEGATE: &str = "/cosmos.staking.v1beta1.MsgUndelegate";
pub const MESSAGE_REDELEGATE: &str = "/cosmos.staking.v1beta1.MsgBeginRedelegate";
pub const MESSAGE_SEND_BETA: &str = "/cosmos.bank.v1beta1.MsgSend";
pub const MESSAGE_REWARD_BETA: &str = "/cosmos.distribution.v1beta1.MsgWithdrawDelegatorReward";
pub const MESSAGE_SEND: &str = "/types.MsgSend";
pub const MESSAGE_EXECUTE_CONTRACT: &str = "/cosmwasm.wasm.v1.MsgExecuteContract";
pub const MESSAGE_IBC_TRANSFER: &str = "/ibc.applications.transfer.v1.MsgTransfer";

pub const SUPPORTED_MESSAGES: &[&str] = &[MESSAGE_SEND, MESSAGE_SEND_BETA, MESSAGE_DELEGATE, MESSAGE_UNDELEGATE, MESSAGE_REDELEGATE, MESSAGE_REWARD_BETA];

pub const EVENTS_WITHDRAW_REWARDS_TYPE: &str = "withdraw_rewards";
pub const EVENTS_ATTRIBUTE_AMOUNT: &str = "amount";

pub const BOND_STATUS_BONDED: &str = "BOND_STATUS_BONDED";
pub const BOND_STATUS_UNBONDED: &str = "BOND_STATUS_UNBONDED";

pub const OSMOSIS_TAKER_FEE_STAKING_REWARDS_BUFFER: &str = "osmo1wd8rxw3j07jcj40en6q5dhcxlsr7c8ulrn29a3";

pub const TRANSFER_GAS_LIMIT: u64 = 200_000;
pub const GAS_PRICE_DECIMALS: u32 = 18;

pub fn default_base_fee(chain: CosmosChain) -> u64 {
    match chain {
        CosmosChain::Thorchain => 2_000_000,
        CosmosChain::Mayachain => 2_000_000_000,
        CosmosChain::Cosmos => 3_000,
        CosmosChain::Osmosis => 10_000,
        CosmosChain::Celestia => 3_000,
        CosmosChain::Sei => 20_000,
        CosmosChain::Injective => 100_000_000_000_000,
        CosmosChain::Noble => 25_000,
    }
}
