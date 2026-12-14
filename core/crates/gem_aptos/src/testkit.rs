use num_bigint::BigUint;
use serde_json::Value;

use crate::models::{Account, DelegationPoolStake, Event, GasSchedule, GasScheduleEntry, Guid, RawTransaction, Transaction, ValidatorInfo, ValidatorSet};
use crate::signer::{EntryFunctionPayload, build_raw_transaction};
use crate::{AccountAddress, FUNGIBLE_ASSET_WITHDRAW_EVENT, KNOWN_VALIDATOR_POOL, STORAGE_FEE_PER_STATE_BYTE_KEY, STORAGE_FEE_PER_STATE_SLOT_KEY};

impl Account {
    pub fn mock() -> Self {
        Self {
            sequence_number: 0,
            authentication_key: "0x6467997d9c3a5bc9f714e17a168984595ce9bec7350645713a1fe7983a7f5fcc".to_string(),
        }
    }
}

impl GasSchedule {
    pub fn mock_with_storage_fees(slot: u64, byte: u64) -> Self {
        Self {
            entries: vec![
                GasScheduleEntry {
                    key: STORAGE_FEE_PER_STATE_SLOT_KEY.to_string(),
                    val: slot,
                },
                GasScheduleEntry {
                    key: STORAGE_FEE_PER_STATE_BYTE_KEY.to_string(),
                    val: byte,
                },
            ],
        }
    }
}

#[cfg(feature = "rpc")]
impl crate::AptosClient<gem_client::testkit::MockClient> {
    pub fn mock_with_simulation(gas_used: u64, has_account: bool, simulated_payload: std::sync::Arc<std::sync::Mutex<Option<Value>>>) -> Self {
        Self::new(
            gem_client::testkit::MockClient::new()
                .with_post(move |_, body| {
                    *simulated_payload.lock().unwrap() = Some(serde_json::from_slice::<Value>(body).unwrap()["payload"].clone());
                    Ok(format!(r#"[{{"success":true,"vm_status":"Executed successfully","gas_used":"{gas_used}"}}]"#).into_bytes())
                })
                .with_get(move |path| match path {
                    "/v1/accounts/0x1/resource/0x1::account::Account" if has_account => Ok(br#"{"type":"0x1::account::Account","data":{}}"#.to_vec()),
                    "/v1/accounts/0x1/resource/0x1::account::Account" => Err(gem_client::ClientError::Http {
                        status: 404,
                        body: br#"{"error_code":"resource_not_found"}"#.to_vec(),
                    }),
                    "/v1/accounts/0x1/resource/0x1::gas_schedule::GasScheduleV2" => Ok(include_bytes!("../testdata/gas_schedule.json").to_vec()),
                    path => panic!("unexpected request {path}"),
                }),
        )
    }
}

impl RawTransaction {
    pub fn mock() -> Self {
        let address = "0x4eb20e735591a85bb58921ef2e6b55c385bba10e817ffe1e02e50deb6c594aef";
        let payload = EntryFunctionPayload {
            payload_type: "entry_function_payload".to_string(),
            function: "0x1::aptos_account::transfer".to_string(),
            type_arguments: Vec::new(),
            arguments: vec![Value::String(address.to_string()), Value::String("100".to_string())],
        };
        let entry_function = payload.to_entry_function(Some(&["address", "u64"])).unwrap();
        build_raw_transaction(AccountAddress::from_hex(address).unwrap(), 1, entry_function, 1500, 100, 1700000000, 1)
    }
}

impl ValidatorSet {
    pub fn mock() -> Self {
        Self {
            active_validators: vec![ValidatorInfo {
                addr: KNOWN_VALIDATOR_POOL.to_string(),
                voting_power: BigUint::from(1u32),
            }],
        }
    }
}

impl DelegationPoolStake {
    pub fn mock(active: u32, inactive: u32, pending_inactive: u32) -> Self {
        Self {
            active: BigUint::from(active),
            inactive: BigUint::from(inactive),
            pending_inactive: BigUint::from(pending_inactive),
        }
    }
}

impl Event {
    pub fn mock_withdraw(store: &AccountAddress, amount: u64) -> Self {
        Self {
            guid: Guid { account_address: "0x0".to_string() },
            data: Some(serde_json::json!({ "amount": amount.to_string(), "store": store.to_string() })),
            event_type: FUNGIBLE_ASSET_WITHDRAW_EVENT.to_string(),
        }
    }
}

impl Transaction {
    pub fn with_event(&self, event: Event) -> Self {
        Self {
            events: Some([self.events.clone().unwrap_or_default(), vec![event]].concat()),
            ..self.clone()
        }
    }
}
