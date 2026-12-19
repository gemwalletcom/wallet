use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::allowlist::AllowlistRule;
use super::format::Formats;
use crate::jsonrpc_types::{JsonRpcCall, JsonRpcRequest, RequestType, has_unique_ids};

const EACH: &str = "[]";

#[derive(Debug, Clone, Deserialize)]
pub struct FieldsRule {
    #[serde(flatten)]
    request: AllowlistRule,
    keep: Keep,
}

impl FieldsRule {
    fn matches_path_request(&self, path: &str, method: &str, body: &[u8], formats: &Formats) -> bool {
        self.request.path_route(path, method, body, formats).is_some_and(|route| route.is_ok())
    }

    fn matches_rpc(&self, call: &JsonRpcCall, formats: &Formats) -> bool {
        self.request.check_rpc(call, formats).is_some_and(|check| check.is_ok())
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub(crate) enum Keep {
    All,
    Fields(BTreeMap<String, Keep>),
    Each(Box<Keep>),
}

impl TryFrom<Vec<String>> for Keep {
    type Error = String;

    fn try_from(paths: Vec<String>) -> Result<Self, Self::Error> {
        if paths.is_empty() {
            return Err("keep lists no fields".to_string());
        }
        paths.iter().try_fold(Self::Fields(BTreeMap::new()), |keep, path| {
            keep.merge(Self::from_path(path)?).ok_or_else(|| format!("field path {path} conflicts with another kept path"))
        })
    }
}

impl Keep {
    fn from_path(path: &str) -> Result<Self, String> {
        path.rsplit('.').try_fold(Self::All, |keep, segment| {
            let name = segment.trim_end_matches(EACH);
            if name.is_empty() || name.contains(['[', ']']) {
                return Err(format!("invalid field path {path}"));
            }
            let keep = segment[name.len()..].matches(EACH).fold(keep, |keep, _| Self::Each(Box::new(keep)));
            Ok(Self::Fields(BTreeMap::from([(name.to_string(), keep)])))
        })
    }

    fn merge(self, other: Self) -> Option<Self> {
        match (self, other) {
            (Self::All, _) | (_, Self::All) => Some(Self::All),
            (Self::Each(keep), Self::Each(other)) => keep.merge(*other).map(|keep| Self::Each(Box::new(keep))),
            (Self::Fields(fields), Self::Fields(other)) => other
                .into_iter()
                .try_fold(fields, |mut fields, (name, keep)| {
                    let keep = match fields.remove(&name) {
                        Some(existing) => existing.merge(keep)?,
                        None => keep,
                    };
                    fields.insert(name, keep);
                    Some(fields)
                })
                .map(Self::Fields),
            (Self::Fields(_), Self::Each(_)) | (Self::Each(_), Self::Fields(_)) => None,
        }
    }

    fn project<'a>(&self, value: &'a RawValue) -> Projection<'a> {
        match self {
            Self::All => Projection::Raw(value),
            Self::Fields(fields) => match serde_json::from_slice::<BTreeMap<String, &RawValue>>(value.get().as_bytes()) {
                Ok(object) if object.keys().any(|name| fields.contains_key(name)) => Projection::Fields(object.into_iter().filter_map(|(name, value)| fields.get(&name).map(|keep| (name, keep.project(value)))).collect()),
                _ => Projection::Raw(value),
            },
            Self::Each(keep) => match serde_json::from_slice::<Vec<&RawValue>>(value.get().as_bytes()) {
                Ok(items) => Projection::Each(items.into_iter().map(|item| keep.project(item)).collect()),
                Err(_) => Projection::Raw(value),
            },
        }
    }
}

#[derive(Serialize)]
#[serde(untagged)]
enum Projection<'a> {
    Raw(&'a RawValue),
    Fields(BTreeMap<String, Projection<'a>>),
    Each(Vec<Projection<'a>>),
}

#[derive(Debug, PartialEq)]
pub(crate) enum ResponseFields<'a> {
    Body(&'a Keep),
    Calls(HashMap<u64, &'a Keep>),
}

impl<'a> ResponseFields<'a> {
    pub(super) fn new(rules: &[&'a FieldsRule], request_type: &RequestType, formats: &Formats) -> Option<Self> {
        let call_keep = |call: &JsonRpcCall| rules.iter().find(|rule| rule.matches_rpc(call, formats)).map(|rule| (call.id, &rule.keep));
        match request_type {
            RequestType::Regular { path, method, body } => rules.iter().find(|rule| rule.matches_path_request(path, method, body, formats)).map(|rule| Self::Body(&rule.keep)),
            RequestType::JsonRpc(JsonRpcRequest::Single(call)) => call_keep(call).map(|keep| Self::Calls(HashMap::from([keep]))),
            RequestType::JsonRpc(JsonRpcRequest::Batch(calls)) => {
                let keeps: HashMap<u64, &Keep> = calls.iter().filter_map(call_keep).collect();
                (!keeps.is_empty() && has_unique_ids(calls)).then_some(Self::Calls(keeps))
            }
        }
    }

    pub(crate) fn project(&self, body: &[u8]) -> Option<Vec<u8>> {
        let response: &RawValue = serde_json::from_slice(body).ok()?;
        let projection = match self {
            Self::Body(keep) => keep.project(response),
            Self::Calls(keeps) => match serde_json::from_slice::<Vec<&RawValue>>(body) {
                Ok(responses) => Projection::Each(responses.into_iter().map(|response| Self::project_call(keeps, response)).collect()),
                Err(_) => Self::project_call(keeps, response),
            },
        };
        serde_json::to_vec(&projection).ok()
    }

    fn project_call<'b>(keeps: &HashMap<u64, &Keep>, response: &'b RawValue) -> Projection<'b> {
        let Ok(fields) = serde_json::from_slice::<BTreeMap<String, &RawValue>>(response.get().as_bytes()) else {
            return Projection::Raw(response);
        };
        let keep = fields.get("id").and_then(|id| serde_json::from_slice::<u64>(id.get().as_bytes()).ok()).and_then(|id| keeps.get(&id));
        match keep {
            Some(keep) => Projection::Fields(
                fields
                    .into_iter()
                    .map(|(name, value)| {
                        let value = if name == "result" { keep.project(value) } else { Projection::Raw(value) };
                        (name, value)
                    })
                    .collect(),
            ),
            None => Projection::Raw(response),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Debug;

    use bytes::Bytes;
    use gem_aptos::models::{Resource, ValidatorSet};
    use gem_bitcoin::models::{BitcoinAccount, BitcoinNodeInfo};
    use gem_cosmos::models::ValidatorsResponse;
    use gem_cosmos::models::block::BlockResponse;
    use gem_hypercore::models::info::InfoRequest;
    use gem_hypercore::models::spot::SpotMeta;
    use gem_hypercore::models::user::UserFee;
    use gem_jsonrpc::types::{JsonRpcResponse, ToJsonRpcRequest};
    use gem_polkadot::models::PolkadotAccountBalance;
    use gem_solana::models::{TokenAccountInfo, ValueResult, VoteAccounts};
    use gem_solana::{SolanaRpc, SolanaTokenAccountsFilter, TOKEN_PROGRAM};
    use gem_stellar::models::{AccountEmpty, StellarTransactionStatus};
    use gem_ton::models::{AddressInformation, Chainhead, JettonWalletsResponse};
    use gem_tron::models::{Block, TriggerConstantContractRequest, TriggerConstantContractResponse, TronAccount, TronAccountRequest, TronAccountUsage, TronContractInfo, TronContractRequest, WitnessesList};
    use primitives::Chain;
    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};

    use super::*;
    use crate::config::{ChainTypesConfig, Config};

    const TRON_ADDRESS: &str = "TFdTEn9dJuqh351y8fyJ3eMmghFsZNwakb";
    const TRON_USDT: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
    const STELLAR_ADDRESS: &str = "GAN2JTIWVKGZIDN5R2AFYLUV4IUXLBG3MQA3R5ECIIM5RUYT74Y3LDOP";
    const HYPERCORE_ADDRESS: &str = "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4";

    fn assert_keeps_core_fields<T: DeserializeOwned + Debug>(chain: Chain, method: &str, path: &str, body: &[u8], response: &str) {
        let request = RequestType::from_request(method, path.to_string(), Bytes::copy_from_slice(body));
        let trimmed = Config::mock().chains.unwrap().types.response_fields(chain, &request).unwrap().project(response.as_bytes()).unwrap();
        let full = serde_json::to_vec(&serde_json::from_str::<Value>(response).unwrap()).unwrap();

        assert!(trimmed.len() < full.len());
        assert_eq!(format!("{:?}", serde_json::from_slice::<T>(&trimmed).unwrap()), format!("{:?}", serde_json::from_str::<T>(response).unwrap()));
    }

    #[test]
    fn test_keep_try_from() {
        let field = |keep: Keep| Keep::Fields(BTreeMap::from([("name".to_string(), keep)]));

        assert_eq!(
            serde_json::from_value::<Keep>(json!(["balance", "status.code", "tokens[].name", "rows[][]", "status.code.value"])).unwrap(),
            Keep::Fields(BTreeMap::from([
                ("balance".to_string(), Keep::All),
                ("rows".to_string(), Keep::Each(Box::new(Keep::Each(Box::new(Keep::All))))),
                ("status".to_string(), Keep::Fields(BTreeMap::from([("code".to_string(), Keep::All)]))),
                ("tokens".to_string(), Keep::Each(Box::new(field(Keep::All)))),
            ]))
        );
        assert_eq!(serde_json::from_value::<Keep>(json!(["name.value", "name"])).unwrap(), field(Keep::All));
        for (paths, error) in [
            (json!([]), "keep lists no fields"),
            (json!(["status..code"]), "invalid field path status..code"),
            (json!(["tokens[]name"]), "invalid field path tokens[]name"),
            (json!(["[].name"]), "invalid field path [].name"),
            (json!(["tokens.name", "tokens[].index"]), "field path tokens[].index conflicts with another kept path"),
        ] {
            assert_eq!(serde_json::from_value::<Keep>(paths).unwrap_err().to_string(), error);
        }
    }

    #[test]
    fn test_project() {
        let keep: Keep = serde_json::from_value(json!(["balance", "status.code", "tokens[].name"])).unwrap();
        let fields = ResponseFields::Body(&keep);
        let project = |body: &str| fields.project(body.as_bytes()).map(|body| String::from_utf8(body).unwrap());

        assert_eq!(
            project(r#"{"nonce": 7, "balance": 123456789012345678901234567890, "status": {"code": 1.10, "text": "ok"}, "tokens": [{"name": "USDC", "id": 1}, {"id": 2}]}"#).as_deref(),
            Some(r#"{"balance":123456789012345678901234567890,"status":{"code":1.10},"tokens":[{"name":"USDC"},{"id": 2}]}"#)
        );
        assert_eq!(project(r#"{"balance": "1", "status": null, "tokens": "none"}"#).as_deref(), Some(r#"{"balance":"1","status":null,"tokens":"none"}"#));
        assert_eq!(project(r#"{"balance": "1", "status": {"text": "ok"}}"#).as_deref(), Some(r#"{"balance":"1","status":{"text": "ok"}}"#));
        assert_eq!(
            project(r#"{"Error": "class org.tron.core.exception.BadItemException"}"#).as_deref(),
            Some(r#"{"Error": "class org.tron.core.exception.BadItemException"}"#)
        );
        assert_eq!(project("{}").as_deref(), Some("{}"));
        assert_eq!(project(r#"["balance"]"#).as_deref(), Some(r#"["balance"]"#));
        assert_eq!(project("Bad Gateway"), None);
        assert_eq!(project(""), None);
    }

    #[test]
    fn test_response_fields() {
        let config: ChainTypesConfig = serde_json::from_value(json!({
            "bitcoin": { "fields": [{ "path": "/api/v2/address/**", "method": "GET", "params": {}, "keep": ["balance"] }] },
            "solana": { "fields": [{ "call": "getBalance", "params": ["*", { "commitment": "confirmed" }], "keep": ["value"] }] }
        }))
        .unwrap();
        let keep: Keep = serde_json::from_value(json!(["balance"])).unwrap();
        let value: Keep = serde_json::from_value(json!(["value"])).unwrap();
        let balance = |id, commitment| json!({ "jsonrpc": "2.0", "method": "getBalance", "params": ["owner", { "commitment": commitment }], "id": id });
        let request = |body: Value| RequestType::from_request("POST", "/".to_string(), Bytes::from(serde_json::to_vec(&body).unwrap()));
        let batch = request(json!([balance(1, "confirmed"), { "jsonrpc": "2.0", "method": "getSlot", "id": 2 }, balance(3, "processed"), balance(4, "confirmed")]));
        let fields = config.response_fields(Chain::Solana, &batch).unwrap();

        assert_eq!(config.response_fields(Chain::Bitcoin, &RequestType::mock_regular("/api/v2/address/bc1q", "GET", b"")), Some(ResponseFields::Body(&keep)));
        assert_eq!(config.response_fields(Chain::Litecoin, &RequestType::mock_regular("/api/v2/address/ltc1q", "GET", b"")), Some(ResponseFields::Body(&keep)));
        assert_eq!(config.response_fields(Chain::Bitcoin, &RequestType::mock_regular("/api/v2/address/bc1q?pageSize=25&details=txs", "GET", b"")), None);
        assert_eq!(config.response_fields(Chain::Bitcoin, &RequestType::mock_regular("/api/v2/address/bc1q", "POST", b"")), None);
        assert_eq!(config.response_fields(Chain::Bitcoin, &RequestType::mock_regular("/api/v2/utxo/bc1q", "GET", b"")), None);
        assert_eq!(config.response_fields(Chain::Ethereum, &RequestType::mock_regular("/api/v2/address/0x", "GET", b"")), None);
        assert_eq!(config.response_fields(Chain::Solana, &request(balance(7, "confirmed"))), Some(ResponseFields::Calls(HashMap::from([(7, &value)]))));
        assert_eq!(config.response_fields(Chain::Solana, &request(balance(7, "processed"))), None);
        assert_eq!(
            config.response_fields(Chain::Solana, &request(json!([balance(1, "confirmed"), { "jsonrpc": "2.0", "method": "getBalance", "params": ["x"], "id": 1 }]))),
            None
        );
        assert_eq!(fields, ResponseFields::Calls(HashMap::from([(1, &value), (4, &value)])));
        assert_eq!(
            String::from_utf8(
                fields
                    .project(
                        br#"[{"jsonrpc":"2.0","result":{"context":{"slot":9},"value":5},"id":1},{"jsonrpc":"2.0","result":9,"id":2},{"jsonrpc":"2.0","result":{"context":{"slot":9},"value":6},"id":3},{"jsonrpc":"2.0","error":{"code":-32005,"message":"Node is behind"},"id":4}]"#
                    )
                    .unwrap()
            )
            .unwrap(),
            r#"[{"id":1,"jsonrpc":"2.0","result":{"value":5}},{"jsonrpc":"2.0","result":9,"id":2},{"jsonrpc":"2.0","result":{"context":{"slot":9},"value":6},"id":3},{"error":{"code":-32005,"message":"Node is behind"},"id":4,"jsonrpc":"2.0"}]"#
        );
        assert_eq!(
            String::from_utf8(ResponseFields::Calls(HashMap::from([(7, &value)])).project(br#"{"jsonrpc":"2.0","result":null,"id":7}"#).unwrap()).unwrap(),
            r#"{"id":7,"jsonrpc":"2.0","result":null}"#
        );
    }

    #[test]
    fn test_chain_rules_keep_core_fields() {
        let tron_account = serde_json::to_vec(&TronAccountRequest {
            address: TRON_ADDRESS.to_string(),
            visible: true,
        })
        .unwrap();
        let tron_call = serde_json::to_vec(&TriggerConstantContractRequest {
            owner_address: TRON_ADDRESS.to_string(),
            contract_address: TRON_USDT.to_string(),
            function_selector: "balanceOf(address)".to_string(),
            parameter: "0000000000000000000000003e3e5d4a1ed72cd4e5a4bd9aa71cd4d24eff0aa7".to_string(),
            fee_limit: None,
            call_value: None,
            visible: true,
        })
        .unwrap();
        let tron_contract = serde_json::to_vec(&TronContractRequest { value: TRON_USDT.to_string(), visible: true }).unwrap();
        let token_accounts = SolanaRpc::GetTokenAccountsByOwner("vines1vzrYbzLMRdu58ou5XTby4qAqVRLmqo36NKPTg".to_string(), SolanaTokenAccountsFilter::ProgramId(TOKEN_PROGRAM.to_string()));
        let vote_accounts = SolanaRpc::GetVoteAccounts { keep_unstaked_delinquents: false };
        let status = include_str!("../../testdata/fields/blockbook_status.json");
        let stellar_account = include_str!("../../testdata/fields/stellar_account.json");

        assert_keeps_core_fields::<BitcoinAccount>(Chain::Bitcoin, "GET", "/api/v2/address/1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", b"", include_str!("../../testdata/fields/blockbook_address.json"));
        assert_keeps_core_fields::<BitcoinNodeInfo>(Chain::Zcash, "GET", "/api/v2/", b"", status);
        assert_keeps_core_fields::<BitcoinNodeInfo>(Chain::Zcash, "GET", "/api/", b"", status);
        assert_keeps_core_fields::<AddressInformation>(
            Chain::Ton,
            "GET",
            "/api/v3/addressInformation?address=UQAzoUpalAaXnVm5MoiYWRZguLFzY0KxFjLv3MkRq5BXz3VV",
            b"",
            include_str!("../../testdata/fields/ton_address_information.json"),
        );
        assert_keeps_core_fields::<Chainhead>(Chain::Ton, "GET", "/api/v3/masterchainInfo", b"", include_str!("../../testdata/fields/ton_masterchain_info.json"));
        assert_keeps_core_fields::<JettonWalletsResponse>(
            Chain::Ton,
            "GET",
            "/api/v3/jetton/wallets?owner_address=EQB3ncyBUTjZUA5EnFKR5_EnOMI9V1tTEAAPaiU71gc4TiUt&limit=100&offset=0",
            b"",
            include_str!("../../testdata/fields/ton_jetton_wallets.json"),
        );
        assert_keeps_core_fields::<TronAccount>(Chain::Tron, "POST", "/wallet/getaccount", &tron_account, include_str!("../../testdata/fields/tron_account.json"));
        assert_keeps_core_fields::<TronAccountUsage>(Chain::Tron, "POST", "/wallet/getaccountresource", &tron_account, include_str!("../../testdata/fields/tron_account_resource.json"));
        assert_keeps_core_fields::<TriggerConstantContractResponse>(Chain::Tron, "POST", "/wallet/triggerconstantcontract", &tron_call, include_str!("../../testdata/fields/tron_trigger_constant_contract.json"));
        assert_keeps_core_fields::<Block>(Chain::Tron, "POST", "/wallet/getnowblock", b"{}", include_str!("../../testdata/fields/tron_now_block.json"));
        assert_keeps_core_fields::<TronContractInfo>(Chain::Tron, "POST", "/wallet/getcontract", &tron_contract, include_str!("../../testdata/fields/tron_contract.json"));
        assert_keeps_core_fields::<WitnessesList>(Chain::Tron, "GET", "/wallet/listwitnesses", b"", include_str!("../../testdata/fields/tron_witnesses.json"));
        assert_keeps_core_fields::<JsonRpcResponse<ValueResult<Vec<TokenAccountInfo>>>>(
            Chain::Solana,
            "POST",
            "/",
            &serde_json::to_vec(&token_accounts.to_jsonrpc_request(1)).unwrap(),
            include_str!("../../testdata/fields/solana_token_accounts.json"),
        );
        assert_keeps_core_fields::<JsonRpcResponse<VoteAccounts>>(
            Chain::Solana,
            "POST",
            "/",
            &serde_json::to_vec(&vote_accounts.to_jsonrpc_request(1)).unwrap(),
            include_str!("../../testdata/fields/solana_vote_accounts.json"),
        );
        assert_keeps_core_fields::<ValidatorsResponse>(
            Chain::Cosmos,
            "GET",
            "/cosmos/staking/v1beta1/validators?status=BOND_STATUS_BONDED&pagination.limit=100",
            b"",
            include_str!("../../testdata/fields/cosmos_validators.json"),
        );
        assert_keeps_core_fields::<BlockResponse>(Chain::Cosmos, "GET", "/cosmos/base/tendermint/v1beta1/blocks/latest", b"", include_str!("../../testdata/fields/cosmos_block_latest.json"));
        assert_keeps_core_fields::<SpotMeta>(
            Chain::HyperCore,
            "POST",
            "/info",
            &serde_json::to_vec(&InfoRequest::SpotMeta).unwrap(),
            include_str!("../../testdata/fields/hypercore_spot_meta.json"),
        );
        assert_keeps_core_fields::<UserFee>(
            Chain::HyperCore,
            "POST",
            "/info",
            &serde_json::to_vec(&InfoRequest::UserFees { user: HYPERCORE_ADDRESS.to_string() }).unwrap(),
            include_str!("../../testdata/fields/hypercore_user_fees.json"),
        );
        assert_keeps_core_fields::<gem_stellar::models::Account>(Chain::Stellar, "GET", &format!("/accounts/{STELLAR_ADDRESS}"), b"", stellar_account);
        assert_keeps_core_fields::<AccountEmpty>(Chain::Stellar, "GET", &format!("/accounts/{STELLAR_ADDRESS}"), b"", stellar_account);
        assert_keeps_core_fields::<StellarTransactionStatus>(
            Chain::Stellar,
            "GET",
            "/transactions/356f0ece1eb64da9569b9a2b7a2fe0c3c5a00346a6ea33915c61f19e9ccdf418",
            b"",
            include_str!("../../testdata/fields/stellar_transaction.json"),
        );
        assert_keeps_core_fields::<gem_algorand::models::Account>(
            Chain::Algorand,
            "GET",
            "/v2/accounts/RXIOUIR5IGFZMIZ7CR7FJXDYY4JI7NZG5UCWCZZNWXUPFJRLG6K6X5ITXM",
            b"",
            include_str!("../../testdata/fields/algorand_account.json"),
        );
        assert_keeps_core_fields::<PolkadotAccountBalance>(
            Chain::Polkadot,
            "GET",
            "/v1/accounts/15oF4uVJwmo4TdGW7VfQxNLavjCXviqxT9S1MgbjMNHr6Sp5/balance-info",
            b"",
            include_str!("../../testdata/fields/polkadot_balance_info.json"),
        );
        assert_keeps_core_fields::<Resource<ValidatorSet>>(Chain::Aptos, "GET", "/v1/accounts/0x1/resource/0x1::stake::ValidatorSet", b"", include_str!("../../testdata/fields/aptos_validator_set.json"));
    }
}
