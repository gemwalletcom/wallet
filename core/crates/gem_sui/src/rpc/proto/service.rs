use super::{FieldMask, Timestamp};
use gem_encoding::protobuf::{proto_decode, proto_encode};

#[derive(Clone, Debug, Default)]
pub struct GetServiceInfoRequest;

proto_encode!(GetServiceInfoRequest {});

#[derive(Clone, Debug, Default)]
pub struct GetServiceInfoResponse {
    pub chain_id: Option<String>,
    pub chain: Option<String>,
    pub checkpoint_height: Option<u64>,
    pub timestamp: Option<Timestamp>,
}

proto_decode!(GetServiceInfoResponse {
    1 => chain_id: optional_string,
    2 => chain: optional_string,
    4 => checkpoint_height: optional_varint_u64,
    5 => timestamp: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct GetEpochRequest {
    pub epoch: Option<u64>,
    pub read_mask: Option<FieldMask>,
}

proto_encode!(GetEpochRequest {
    1 => epoch: optional_varint_u64,
    2 => read_mask: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct GetEpochResponse {
    pub epoch: Option<Epoch>,
}

proto_decode!(GetEpochResponse {
    1 => epoch: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct Epoch {
    pub epoch: u64,
    pub system_state: Option<SystemState>,
    pub start: Option<Timestamp>,
    pub reference_gas_price: Option<u64>,
}

proto_decode!(Epoch {
    1 => epoch: varint_u64,
    3 => system_state: optional_message,
    6 => start: optional_message,
    8 => reference_gas_price: optional_varint_u64,
});

#[derive(Clone, Debug, Default)]
pub struct SystemState {
    pub validators: Option<ValidatorSet>,
    pub parameters: Option<SystemParameters>,
}

proto_decode!(SystemState {
    4 => validators: optional_message,
    6 => parameters: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct SystemParameters {
    pub epoch_duration_ms: Option<u64>,
    pub stake_subsidy_start_epoch: Option<u64>,
}

proto_decode!(SystemParameters {
    1 => epoch_duration_ms: optional_varint_u64,
    2 => stake_subsidy_start_epoch: optional_varint_u64,
});

#[derive(Clone, Debug, Default)]
pub struct ValidatorSet {
    pub active_validators: Vec<Validator>,
}

proto_decode!(ValidatorSet {
    2 => active_validators: repeated_message,
});

#[derive(Clone, Debug, Default)]
pub struct Validator {
    pub address: Option<String>,
    pub staking_pool: Option<StakingPool>,
}

proto_decode!(Validator {
    2 => address: optional_string,
    32 => staking_pool: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct StakingPool {
    pub id: Option<String>,
    pub sui_balance: Option<u64>,
    pub pool_token_balance: Option<u64>,
}

proto_decode!(StakingPool {
    1 => id: optional_string,
    4 => sui_balance: optional_varint_u64,
    6 => pool_token_balance: optional_varint_u64,
});
