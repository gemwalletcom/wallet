use crate::{COMMITMENT_CONFIRMED, method};
use gem_jsonrpc::types::ToJsonRpcRequest;
use serde_json::{Value, json};
use strum::AsRefStr;

#[derive(Clone, Copy, Debug, AsRefStr)]
#[strum(serialize_all = "camelCase")]
pub enum SolanaAccountEncoding {
    Base64,
    JsonParsed,
}

#[derive(Clone, Debug)]
pub enum SolanaTokenAccountsFilter {
    Mint(String),
    ProgramId(String),
}

impl SolanaTokenAccountsFilter {
    fn value(&self) -> Value {
        match self {
            Self::Mint(mint) => json!({ "mint": mint }),
            Self::ProgramId(program_id) => json!({ "programId": program_id }),
        }
    }
}

#[derive(Clone, Debug)]
pub enum SolanaProgramAccountsFilter {
    Memcmp { offset: usize, bytes: String },
    DataSize(u64),
}

impl SolanaProgramAccountsFilter {
    fn value(&self) -> Value {
        match self {
            Self::Memcmp { offset, bytes } => json!({ "memcmp": { "offset": offset, "bytes": bytes } }),
            Self::DataSize(size) => json!({ "dataSize": size }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolanaDataSlice {
    pub offset: usize,
    pub length: usize,
}

impl SolanaDataSlice {
    fn value(&self) -> Value {
        json!({ "offset": self.offset, "length": self.length })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub enum SolanaRpcConfig {
    #[default]
    Default,
    Confirmed,
}

#[derive(Clone, Debug)]
pub enum SolanaRpc {
    GetAccountInfo(String, SolanaAccountEncoding),
    GetBalance(String),
    GetBlock(u64),
    GetEpochInfo(SolanaRpcConfig),
    GetGenesisHash,
    GetInflationRate,
    GetLatestBlockhash(SolanaRpcConfig),
    GetMultipleAccounts(Vec<String>),
    GetMultipleAccountsSlice(Vec<String>, SolanaDataSlice),
    GetProgramAccounts(String, Vec<SolanaProgramAccountsFilter>),
    GetProgramAccountsSlice(String, Vec<SolanaProgramAccountsFilter>, SolanaDataSlice),
    GetRecentPrioritizationFees(Vec<String>),
    GetSignaturesForAddress { address: String, limit: usize },
    GetSlot(SolanaRpcConfig),
    GetSupply,
    GetTokenAccountsByOwner(String, SolanaTokenAccountsFilter),
    GetTransaction(String),
    GetVoteAccounts { keep_unstaked_delinquents: bool },
    SendTransaction { data: String, skip_preflight: Option<bool> },
    SimulateTransaction { data: String, account: Option<String> },
}

impl ToJsonRpcRequest for SolanaRpc {
    fn method(&self) -> &'static str {
        match self {
            Self::GetAccountInfo(_, _) => method::GET_ACCOUNT_INFO,
            Self::GetBalance(_) => method::GET_BALANCE,
            Self::GetBlock(_) => method::GET_BLOCK,
            Self::GetEpochInfo(_) => method::GET_EPOCH_INFO,
            Self::GetGenesisHash => method::GET_GENESIS_HASH,
            Self::GetInflationRate => method::GET_INFLATION_RATE,
            Self::GetLatestBlockhash(_) => method::GET_LATEST_BLOCKHASH,
            Self::GetMultipleAccounts(_) | Self::GetMultipleAccountsSlice(_, _) => method::GET_MULTIPLE_ACCOUNTS,
            Self::GetProgramAccounts(_, _) | Self::GetProgramAccountsSlice(_, _, _) => method::GET_PROGRAM_ACCOUNTS,
            Self::GetRecentPrioritizationFees(_) => method::GET_RECENT_PRIORITIZATION_FEES,
            Self::GetSignaturesForAddress { .. } => method::GET_SIGNATURES_FOR_ADDRESS,
            Self::GetSlot(_) => method::GET_SLOT,
            Self::GetSupply => method::GET_SUPPLY,
            Self::GetTokenAccountsByOwner(_, _) => method::GET_TOKEN_ACCOUNTS_BY_OWNER,
            Self::GetTransaction(_) => method::GET_TRANSACTION,
            Self::GetVoteAccounts { .. } => method::GET_VOTE_ACCOUNTS,
            Self::SendTransaction { .. } => method::SEND_TRANSACTION,
            Self::SimulateTransaction { .. } => method::SIMULATE_TRANSACTION,
        }
    }

    fn params(&self) -> Value {
        match self {
            Self::GetAccountInfo(address, encoding) => json!([address, confirmed_encoding_config(*encoding)]),
            Self::GetBalance(address) => json!([address, confirmed_config(json!({}))]),
            Self::GetBlock(slot) => json!([
                slot,
                confirmed_config(json!({
                    "encoding": "json",
                    "transactionDetails": "full",
                    "rewards": false,
                    "maxSupportedTransactionVersion": 1,
                }))
            ]),
            Self::GetEpochInfo(config) | Self::GetLatestBlockhash(config) | Self::GetSlot(config) => config.params(),
            Self::GetGenesisHash | Self::GetInflationRate => json!([]),
            Self::GetMultipleAccounts(addresses) => json!([addresses, confirmed_encoding_config(SolanaAccountEncoding::Base64)]),
            Self::GetMultipleAccountsSlice(addresses, slice) => json!([
                addresses,
                confirmed_config(json!({
                    "encoding": SolanaAccountEncoding::Base64.as_ref(),
                    "dataSlice": slice.value(),
                }))
            ]),
            Self::GetProgramAccounts(program, filters) => json!([
                program,
                confirmed_config(json!({
                    "encoding": SolanaAccountEncoding::JsonParsed.as_ref(),
                    "filters": filters.iter().map(SolanaProgramAccountsFilter::value).collect::<Vec<_>>(),
                }))
            ]),
            Self::GetProgramAccountsSlice(program, filters, slice) => json!([
                program,
                confirmed_config(json!({
                    "encoding": SolanaAccountEncoding::Base64.as_ref(),
                    "dataSlice": slice.value(),
                    "filters": filters.iter().map(SolanaProgramAccountsFilter::value).collect::<Vec<_>>(),
                }))
            ]),
            Self::GetRecentPrioritizationFees(addresses) => {
                if addresses.is_empty() {
                    json!([])
                } else {
                    json!([addresses])
                }
            }
            Self::GetSignaturesForAddress { address, limit } => json!([address, confirmed_config(json!({ "limit": limit }))]),
            Self::GetSupply => json!([confirmed_config(json!({
                "excludeNonCirculatingAccountsList": true,
            }))]),
            Self::GetTokenAccountsByOwner(owner, filter) => json!([owner, filter.value(), confirmed_encoding_config(SolanaAccountEncoding::JsonParsed)]),
            Self::GetTransaction(signature) => json!([
                signature,
                confirmed_config(json!({
                    "encoding": "json",
                    "maxSupportedTransactionVersion": 1,
                }))
            ]),
            Self::GetVoteAccounts { keep_unstaked_delinquents } => json!([confirmed_config(json!({
                "keepUnstakedDelinquents": keep_unstaked_delinquents,
            }))]),
            Self::SendTransaction { data, skip_preflight } => {
                let mut config = json!({
                    "encoding": SolanaAccountEncoding::Base64.as_ref(),
                    "preflightCommitment": COMMITMENT_CONFIRMED,
                });
                if let Some(skip_preflight) = skip_preflight {
                    config["skipPreflight"] = (*skip_preflight).into();
                }
                json!([data, config])
            }
            Self::SimulateTransaction { data, account } => {
                let mut config = confirmed_config(json!({
                    "encoding": SolanaAccountEncoding::Base64.as_ref(),
                    "sigVerify": false,
                    "replaceRecentBlockhash": true,
                }));
                if let Some(account) = account {
                    config["accounts"] = json!({ "encoding": SolanaAccountEncoding::Base64.as_ref(), "addresses": [account] });
                }
                json!([data, config])
            }
        }
    }
}

fn confirmed_config(mut config: Value) -> Value {
    if let Some(object) = config.as_object_mut() {
        object.insert("commitment".to_string(), COMMITMENT_CONFIRMED.into());
    }
    config
}

fn confirmed_encoding_config(encoding: SolanaAccountEncoding) -> Value {
    confirmed_config(json!({ "encoding": encoding.as_ref() }))
}

impl SolanaRpcConfig {
    fn params(self) -> Value {
        match self {
            Self::Default => json!([]),
            Self::Confirmed => json!([confirmed_config(json!({}))]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_request(rpc: SolanaRpc, method: &str, params: Value) {
        let request = rpc.to_jsonrpc_request(42);
        assert_eq!(request.id, 42);
        assert_eq!(request.method, method);
        assert_eq!(request.params, params);
    }

    #[test]
    fn builds_block_and_transaction_requests_that_accept_version_one() {
        assert_request(
            SolanaRpc::GetBlock(7),
            method::GET_BLOCK,
            json!([
                7,
                {"commitment": "confirmed", "encoding": "json", "transactionDetails": "full", "rewards": false, "maxSupportedTransactionVersion": 1}
            ]),
        );
        assert_request(
            SolanaRpc::GetTransaction("signature".into()),
            method::GET_TRANSACTION,
            json!(["signature", {"commitment": "confirmed", "encoding": "json", "maxSupportedTransactionVersion": 1}]),
        );
    }

    #[test]
    fn builds_signatures_for_address_request() {
        assert_request(
            SolanaRpc::GetSignaturesForAddress { address: "address".into(), limit: 2 },
            method::GET_SIGNATURES_FOR_ADDRESS,
            json!(["address", {"commitment": "confirmed", "limit": 2}]),
        );
    }

    #[test]
    fn builds_configured_account_request() {
        assert_request(
            SolanaRpc::GetAccountInfo("address".into(), SolanaAccountEncoding::Base64),
            method::GET_ACCOUNT_INFO,
            json!(["address", {"commitment": "confirmed", "encoding": "base64"}]),
        );
    }

    #[test]
    fn builds_simulate_transaction_request() {
        let request = |account: Option<String>| SolanaRpc::SimulateTransaction { data: "transaction".into(), account };
        assert_request(
            request(None),
            method::SIMULATE_TRANSACTION,
            json!(["transaction", {"commitment": "confirmed", "encoding": "base64", "sigVerify": false, "replaceRecentBlockhash": true}]),
        );
        assert_request(
            request(Some("wallet".into())),
            method::SIMULATE_TRANSACTION,
            json!(["transaction", {
                "commitment": "confirmed",
                "encoding": "base64",
                "sigVerify": false,
                "replaceRecentBlockhash": true,
                "accounts": {"encoding": "base64", "addresses": ["wallet"]}
            }]),
        );
    }

    #[test]
    fn builds_token_accounts_request() {
        assert_request(
            SolanaRpc::GetTokenAccountsByOwner("owner".into(), SolanaTokenAccountsFilter::Mint("mint".into())),
            method::GET_TOKEN_ACCOUNTS_BY_OWNER,
            json!(["owner", {"mint": "mint"}, {"commitment": "confirmed", "encoding": "jsonParsed"}]),
        );
    }

    #[test]
    fn builds_program_accounts_filter_request() {
        assert_request(
            SolanaRpc::GetProgramAccounts("program".into(), vec![SolanaProgramAccountsFilter::Memcmp { offset: 12, bytes: "owner".into() }]),
            method::GET_PROGRAM_ACCOUNTS,
            json!(["program", {
                "commitment": "confirmed",
                "encoding": "jsonParsed",
                "filters": [{"memcmp": {"offset": 12, "bytes": "owner"}}]
            }]),
        );
    }

    #[test]
    fn builds_program_accounts_slice_request() {
        assert_request(
            SolanaRpc::GetProgramAccountsSlice(
                "program".into(),
                vec![SolanaProgramAccountsFilter::DataSize(1112), SolanaProgramAccountsFilter::Memcmp { offset: 168, bytes: "mint".into() }],
                SolanaDataSlice { offset: 680, length: 8 },
            ),
            method::GET_PROGRAM_ACCOUNTS,
            json!(["program", {
                "commitment": "confirmed",
                "encoding": "base64",
                "dataSlice": {"offset": 680, "length": 8},
                "filters": [{"dataSize": 1112}, {"memcmp": {"offset": 168, "bytes": "mint"}}]
            }]),
        );
    }

    #[test]
    fn omits_optional_config_when_absent() {
        assert_request(SolanaRpc::GetLatestBlockhash(SolanaRpcConfig::Default), method::GET_LATEST_BLOCKHASH, json!([]));
    }

    #[test]
    fn includes_confirmed_config_when_requested() {
        assert_request(SolanaRpc::GetSlot(SolanaRpcConfig::Confirmed), method::GET_SLOT, json!([{"commitment": "confirmed"}]));
    }

    #[test]
    fn excludes_supply_account_list() {
        assert_request(SolanaRpc::GetSupply, method::GET_SUPPLY, json!([{"commitment": "confirmed", "excludeNonCirculatingAccountsList": true}]));
    }

    #[test]
    fn omits_empty_prioritization_fee_accounts() {
        assert_request(SolanaRpc::GetRecentPrioritizationFees(vec![]), method::GET_RECENT_PRIORITIZATION_FEES, json!([]));
    }

    #[test]
    fn builds_broadcast_request() {
        assert_request(
            SolanaRpc::SendTransaction {
                data: "signed-transaction".into(),
                skip_preflight: Some(true),
            },
            method::SEND_TRANSACTION,
            json!(["signed-transaction", {"encoding": "base64", "preflightCommitment": "confirmed", "skipPreflight": true}]),
        );
    }
}
