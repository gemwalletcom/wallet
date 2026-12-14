use num_bigint::BigUint;
use primitives::hex;
use std::error::Error;

use async_trait::async_trait;
use chain_traits::{ChainSimulation, ChainToken};
use futures::future::join_all;
use gem_client::Client;
use primitives::Address as _;
use primitives::{Asset, AssetId, Chain, DateTime, SimulationBalanceChange, SimulationHeader, SimulationInput, SimulationResult};
use simulation::approval::ApprovalRequest;

use crate::address::TronAddress;
use crate::models::TronRpcError;
use crate::provider::simulation_mapper::{map_execution_error, map_simulation_result, map_stake_simulation};
use crate::provider::staking_mapper::map_withdrawable_unfreeze;
use crate::rpc::TronProvider;
use crate::transaction::approval::PERMIT2_APPROVE_SELECTOR;
use crate::transaction::{TronContract, decode_wallet_connect_single_contract, decode_wallet_connect_trigger_smart_contract};
use crate::trc20::is_approval_call;
use crate::{TransactionApproval, decode_wallet_connect_approval};

#[async_trait]
impl<C: Client> ChainSimulation for TronProvider<C> {
    async fn simulate_transaction(&self, input: SimulationInput) -> Result<SimulationResult, Box<dyn Error + Send + Sync>> {
        let Some(contract_data) = decode_wallet_connect_trigger_smart_contract(&input.encoded_transaction)? else {
            return Ok(self.stake_simulation(&input.encoded_transaction).await.unwrap_or_default());
        };

        let data = hex::decode(&contract_data.data)?;
        if (is_approval_call(&data) || data.starts_with(&PERMIT2_APPROVE_SELECTOR))
            && let Some(TransactionApproval { approval, contract, expiration }) = decode_wallet_connect_approval(&input.encoded_transaction)?
        {
            let spender_is_externally_owned = !self.get_contract(&approval.spender).await?.is_deployed();
            return Ok(ApprovalRequest::token_approval(Chain::Tron, contract, approval, expiration).review(spender_is_externally_owned));
        }

        let owner = TronAddress::from_hex_or_base58(&contract_data.owner_address).ok_or("invalid owner address")?;
        let call_value = contract_data.call_value.filter(|value| *value > 0);

        let SimulationResult { warnings, balance_changes, payload, .. } = match self.trigger_smart_contract_call(&contract_data).await {
            Ok(response) => map_simulation_result(&owner, &response, call_value),
            Err(error) => match error.downcast_ref::<TronRpcError>() {
                Some(error) => map_execution_error(error),
                None => return Err(error),
            },
        };

        let assets = join_all(balance_changes.iter().map(|change| async move {
            match &change.asset_id.token_id {
                None => Some(Asset::from_chain(Chain::Tron)),
                Some(token_id) => self.get_token_data(token_id.clone()).await.ok(),
            }
        }))
        .await;
        let balance_changes = SimulationBalanceChange::with_assets(balance_changes, assets);

        Ok(SimulationResult {
            warnings,
            balance_changes,
            payload,
            header: call_value.map(|value| SimulationHeader {
                asset_id: AssetId::from_chain(Chain::Tron),
                value: Some(BigUint::from(value)),
                is_unlimited: false,
            }),
        })
    }
}

impl<C: Client> TronProvider<C> {
    async fn stake_simulation(&self, encoded_transaction: &str) -> Option<SimulationResult> {
        let contract = decode_wallet_connect_single_contract(encoded_transaction).ok().flatten()?;
        let withdrawal = match &contract {
            TronContract::WithdrawBalance { owner } => self.get_reward(&owner.encode()).await.ok().map(|reward| BigUint::from(reward.reward)),
            TronContract::WithdrawExpireUnfreeze { owner } => self.get_account(&owner.encode()).await.ok().map(|account| map_withdrawable_unfreeze(account, DateTime::now())),
            TronContract::Transfer { .. }
            | TronContract::TriggerSmart(_)
            | TronContract::VoteWitness { .. }
            | TronContract::FreezeBalanceV2 { .. }
            | TronContract::UnfreezeBalanceV2 { .. }
            | TronContract::DelegateResource { .. }
            | TronContract::UnDelegateResource { .. } => None,
        };
        map_stake_simulation(&contract, withdrawal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::TronClient;
    use gem_client::testkit::MockClient;
    use num_bigint::BigInt;
    use primitives::{
        Resource, SimulationPayloadField, SimulationPayloadFieldDisplay, SimulationPayloadFieldKind, SimulationPayloadValue, SimulationSeverity, SimulationWarning, SimulationWarningApproval, SimulationWarningType, TransactionType,
    };
    use std::time::Duration;

    const CONTRACT_SPENDER: &str = r#"{"origin_address":"TU3rMHyWHzeEJBReWLzHko728hbz6MtfNg"}"#;
    const WALLET_SPENDER: &str = "{}";

    fn provider_with_spender(response: &'static str) -> TronProvider<MockClient> {
        TronProvider::new_rpc_only(TronClient::new(MockClient::new().with_post(move |path, _| {
            assert_eq!(path, "/wallet/getcontract");
            Ok(response.as_bytes().to_vec())
        })))
    }

    #[tokio::test]
    async fn test_simulate_transaction_decodes_approval() {
        let data = include_str!("../../../gem_wallet_connect/testdata/tron_send_transaction.json");
        let result = provider_with_spender(CONTRACT_SPENDER).simulate_transaction(SimulationInput::new(data)).await.unwrap();
        assert_eq!(
            result.header,
            Some(SimulationHeader {
                asset_id: AssetId::from_token(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
                value: Some(BigUint::from(0u32)),
                is_unlimited: false,
            })
        );
        assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Approve"));
        assert_eq!(result.payload[2].value, SimulationPayloadValue::address("TJoSEwEqt7cT3TUwmEoUYnYs5cZR3xSukM"));
    }

    #[tokio::test]
    async fn test_simulate_transaction_warns_about_an_approval_to_a_wallet() {
        let data = include_str!("../../testdata/wallet_connect_approval_to_wallet.json");
        let usdt = AssetId::from_token(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t");

        let to_wallet = provider_with_spender(WALLET_SPENDER).simulate_transaction(SimulationInput::new(data)).await.unwrap();
        let to_contract = provider_with_spender(CONTRACT_SPENDER).simulate_transaction(SimulationInput::new(data)).await.unwrap();

        assert_eq!(to_wallet.warnings, vec![SimulationWarning::new(SimulationSeverity::Warning, SimulationWarningType::ExternallyOwnedSpender, None)]);
        assert_eq!(
            to_wallet.header,
            Some(SimulationHeader {
                asset_id: usdt.clone(),
                value: None,
                is_unlimited: true
            })
        );
        assert_eq!(to_wallet.payload[2].value, SimulationPayloadValue::address("TQmowiq7JDW24mfkgk91ZVzQZgAFDMRMwE"));
        assert_eq!(
            to_contract.warnings,
            vec![SimulationWarning::new(
                SimulationSeverity::Low,
                SimulationWarningType::TokenApproval(SimulationWarningApproval { asset_id: usdt, value: None }),
                None
            )]
        );
    }

    #[tokio::test]
    async fn test_simulate_transaction_decodes_increase_approval() {
        let mut data: serde_json::Value = serde_json::from_str(include_str!("../../../gem_wallet_connect/testdata/tron_send_transaction.json")).unwrap();
        let spender_word = "00000000000000000000000060e00625a95cbc180f290e2611c826f90eeba56f";
        data["transaction"]["raw_data"]["contract"][0]["parameter"]["value"]["data"] = format!("d73dd623{spender_word}{}", "ff".repeat(32)).into();
        data["transaction"].as_object_mut().unwrap().remove("raw_data_hex");
        data["transaction"].as_object_mut().unwrap().remove("txID");
        let result = provider_with_spender(CONTRACT_SPENDER).simulate_transaction(SimulationInput::new(data.to_string())).await.unwrap();
        assert_eq!(
            result.header,
            Some(SimulationHeader {
                asset_id: AssetId::from_token(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
                value: None,
                is_unlimited: true,
            })
        );
        assert_eq!(result.payload[2].value, SimulationPayloadValue::address("TJoSEwEqt7cT3TUwmEoUYnYs5cZR3xSukM"));
        assert_eq!(result.warnings.len(), 1);
    }

    #[tokio::test]
    async fn test_simulate_transaction_decodes_permit2_approval() {
        let data = include_str!("../../testdata/wallet_connect_permit2_approval.json");
        let result = provider_with_spender(CONTRACT_SPENDER).simulate_transaction(SimulationInput::new(data)).await.unwrap();
        assert_eq!(
            result.header,
            Some(SimulationHeader {
                asset_id: AssetId::from_token(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
                value: None,
                is_unlimited: true,
            })
        );
        assert_eq!(
            result.payload.iter().map(|field| field.value.clone()).collect::<Vec<_>>(),
            vec![
                SimulationPayloadValue::text("Approve"),
                SimulationPayloadValue::address("TTJxU3P8rHycAyFY4kVtGNfmnMH4ezcuM9"),
                SimulationPayloadValue::address("TQqgNg13s2DjvXhW1ky4v6TsR8wZGvb7Y4"),
                SimulationPayloadValue::address("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
                SimulationPayloadValue::text("Unlimited"),
                SimulationPayloadValue::unix_timestamp(1_791_689_320)
            ]
        );
        assert_eq!(result.warnings.len(), 1);
    }

    #[tokio::test]
    async fn test_simulate_transaction_warns_about_a_permit2_approval_that_lasts_too_long() {
        let mut data: serde_json::Value = serde_json::from_str(include_str!("../../testdata/wallet_connect_permit2_approval.json")).unwrap();
        let transaction = data["transaction"].as_object_mut().unwrap();
        transaction.remove("raw_data_hex");
        transaction.remove("txID");
        let call = &mut transaction["raw_data"]["contract"][0]["parameter"]["value"]["data"];
        *call = call
            .as_str()
            .unwrap()
            .replace(&format!("{:0>64}", "f".repeat(40)), &format!("{:0>64}", "0f4240"))
            .replace(&format!("{:0>64}", "6acb0268"), &format!("{:0>64}", "f".repeat(12)))
            .into();

        let result = provider_with_spender(CONTRACT_SPENDER).simulate_transaction(SimulationInput::new(data.to_string())).await.unwrap();

        assert_eq!(
            result.warnings,
            vec![
                SimulationWarning::new(
                    SimulationSeverity::Low,
                    SimulationWarningType::TokenApproval(SimulationWarningApproval {
                        asset_id: AssetId::from_token(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
                        value: Some(BigInt::from(1_000_000)),
                    }),
                    None
                ),
                SimulationWarning::new(SimulationSeverity::Warning, SimulationWarningType::ValidationError, Some("Excessive expiration".to_string())),
            ]
        );
    }

    #[tokio::test]
    async fn test_simulate_transaction_rejects_malformed_approval_calldata() {
        let mock = MockClient::new().with_post(|_, _| Ok(br#"{"result":{"result":true},"constant_result":[],"energy_used":100}"#.to_vec()));
        let client = TronProvider::new_rpc_only(TronClient::new(mock));
        let mut payload: serde_json::Value = serde_json::from_str(include_str!("../../../gem_wallet_connect/testdata/tron_send_transaction.json")).unwrap();
        let transaction = payload["transaction"].as_object_mut().unwrap();
        transaction.remove("raw_data_hex");
        transaction.remove("txID");
        let call = &mut transaction["raw_data"]["contract"][0]["parameter"]["value"]["data"];
        *call = call.as_str().unwrap().replacen("095ea7b3", "095ea7b3ff", 1).into();

        let error = client.simulate_transaction(SimulationInput::new(payload.to_string())).await.unwrap_err();

        assert_eq!(error.to_string(), "Invalid input: Invalid TRC20 approval calldata");
    }

    #[tokio::test]
    async fn test_simulate_transaction_surfaces_call_value_as_header() {
        let mock = MockClient::new().with_post(|_, _| Ok(br#"{"result":{"result":true},"constant_result":[],"energy_used":100}"#.to_vec()));
        let client = TronProvider::new_rpc_only(TronClient::new(mock));
        let input = SimulationInput::new(include_str!("../../testdata/wallet_connect_trigger_smart_contract.json"));

        let result = client.simulate_transaction(input).await.unwrap();

        assert_eq!(
            result.header,
            Some(SimulationHeader {
                asset_id: AssetId::from_chain(Chain::Tron),
                value: Some(BigUint::from(27_334_102u32)),
                is_unlimited: false,
            })
        );
        assert_eq!(
            result.balance_changes,
            vec![SimulationBalanceChange::new(AssetId::from_chain(Chain::Tron), BigInt::from(-27_334_102)).with_asset(Asset::from_chain(Chain::Tron))]
        );
    }

    #[tokio::test]
    async fn test_simulate_transaction_decodes_swap_logs() {
        let fixture = include_str!("../../testdata/trigger_constant_contract_swap_with_logs.json");
        let mock = MockClient::new().with_post(move |_, _| Ok(fixture.as_bytes().to_vec()));
        let client = TronProvider::new_rpc_only(TronClient::new(mock));
        let encoded_transaction = include_str!("../../testdata/wallet_connect_swap_trigger_smart_contract.json");

        let result = ChainSimulation::simulate_transaction(&client, SimulationInput::new(encoded_transaction)).await.unwrap();

        assert!(result.warnings.is_empty());
        assert_eq!(
            result.header,
            Some(SimulationHeader {
                asset_id: AssetId::from_chain(Chain::Tron),
                value: Some(BigUint::from(1_000_000u32)),
                is_unlimited: false,
            })
        );
        assert_eq!(result.balance_changes.len(), 2);
        assert_eq!(result.balance_changes[0].asset_id, AssetId::from_chain(Chain::Tron));
        assert_eq!(result.balance_changes[0].value, BigInt::from(-1000000i64));
        let output_token = TronAddress::from_hex("4e4bee11cea0070f957b98fd8cf4138ef3295e0e").unwrap().encode();
        assert_eq!(result.balance_changes[1].asset_id, AssetId::from_token(Chain::Tron, &output_token));
        assert_eq!(result.balance_changes[1].value, BigInt::from(329114i64));
    }

    #[tokio::test]
    async fn test_simulate_transaction_reverted_contract_call_returns_warning() {
        let mock = MockClient::new().with_post(|_, _| Ok(include_str!("../../testdata/trigger_constant_contract_reverted.json").as_bytes().to_vec()));
        let client = TronProvider::new_rpc_only(TronClient::new(mock));
        let encoded_transaction = include_str!("../../testdata/wallet_connect_swap_trigger_smart_contract.json");

        let result = ChainSimulation::simulate_transaction(&client, SimulationInput::new(encoded_transaction)).await.unwrap();

        assert_eq!(
            result,
            SimulationResult {
                warnings: vec![SimulationWarning::execution_error("REVERT opcode executed")],
                header: Some(SimulationHeader {
                    asset_id: AssetId::from_chain(Chain::Tron),
                    value: Some(BigUint::from(1_000_000u32)),
                    is_unlimited: false,
                }),
                ..SimulationResult::default()
            }
        );
    }

    #[tokio::test]
    async fn test_simulate_transaction_describes_a_resource_delegation() {
        let client = TronProvider::new_rpc_only(TronClient::new(MockClient::new()));
        let fixtures: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../testdata/wallet_connect_resource_delegation.json")).unwrap();
        let locked = fixtures.into_iter().find(|fixture| fixture["name"] == "delegate_energy_locked").unwrap();
        let input = SimulationInput::new(serde_json::json!({ "transaction": locked["transaction"] }).to_string());

        let result = client.simulate_transaction(input).await.unwrap();

        let primary = SimulationPayloadFieldDisplay::Primary;
        assert_eq!(
            result,
            SimulationResult {
                payload: vec![
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Method, SimulationPayloadValue::text("DelegateResourceContract"), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Recipient, SimulationPayloadValue::address("THTR75o8xXAgCTQqpiot2AFRAjvW1tSbVV"), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Resource, SimulationPayloadValue::Resource(Resource::Energy), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::LockTime, SimulationPayloadValue::Duration(Duration::from_secs(86400)), primary),
                ],
                header: Some(SimulationHeader {
                    asset_id: AssetId::from_chain(Chain::Tron),
                    value: Some(BigUint::from(2_000_000u32)),
                    is_unlimited: false,
                }),
                ..SimulationResult::default()
            }
        );
    }

    #[tokio::test]
    async fn test_simulate_transaction_shows_the_rewards_a_withdrawal_claims() {
        let fixtures: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../testdata/wallet_connect_resource_delegation.json")).unwrap();
        let mut transaction = fixtures[0]["transaction"].clone();
        transaction["raw_data"]["contract"][0] = serde_json::json!({
            "type": "WithdrawBalanceContract",
            "parameter": {
                "type_url": "type.googleapis.com/protocol.WithdrawBalanceContract",
                "value": { "owner_address": transaction["raw_data"]["contract"][0]["parameter"]["value"]["owner_address"].clone() }
            }
        });
        let raw_data = serde_json::from_value::<crate::transaction::RawDataJson>(transaction["raw_data"].clone()).unwrap().encode().unwrap();
        transaction["raw_data_hex"] = serde_json::json!(hex::encode(&raw_data));
        transaction["txID"] = serde_json::json!(hex::encode(gem_hash::sha2::sha256(&raw_data)));
        let input = SimulationInput::new(serde_json::json!({ "transaction": transaction }).to_string());

        let rewarded = TronProvider::new_rpc_only(TronClient::new(MockClient::new().with_post(|_, _| Ok(br#"{"reward":7000000}"#.to_vec()))));
        let failing = TronProvider::new_rpc_only(TronClient::new(MockClient::new()));
        let action = vec![SimulationPayloadField::standard(
            SimulationPayloadFieldKind::Action,
            SimulationPayloadValue::Action(TransactionType::StakeRewards),
            SimulationPayloadFieldDisplay::Primary,
        )];

        assert_eq!(
            rewarded.simulate_transaction(input.clone()).await.unwrap(),
            SimulationResult {
                payload: action.clone(),
                header: Some(SimulationHeader {
                    asset_id: AssetId::from_chain(Chain::Tron),
                    value: Some(BigUint::from(7_000_000u32)),
                    is_unlimited: false,
                }),
                ..SimulationResult::default()
            }
        );
        assert_eq!(
            failing.simulate_transaction(input).await.unwrap(),
            SimulationResult {
                payload: action,
                ..SimulationResult::default()
            },
            "a node that cannot answer still leaves the action on the review"
        );
    }

    #[tokio::test]
    async fn test_simulate_transaction_without_type_url() {
        let fixture = include_str!("../../testdata/trigger_constant_contract_swap_with_logs.json");
        let client = TronProvider::new_rpc_only(TronClient::new(MockClient::new().with_post(move |_, _| Ok(fixture.as_bytes().to_vec()))));
        let mut payload: serde_json::Value = serde_json::from_str(include_str!("../../testdata/wallet_connect_swap_trigger_smart_contract.json")).unwrap();
        payload["transaction"]["raw_data"]["contract"][0]["parameter"].as_object_mut().unwrap().remove("type_url");

        let result = client.simulate_transaction(SimulationInput::new(payload.to_string())).await.unwrap();

        assert_eq!(result.balance_changes.len(), 2);
    }

    #[tokio::test]
    async fn test_simulate_transaction_rejects_unsignable_payload() {
        let client = TronProvider::new_rpc_only(TronClient::new(MockClient::new()));
        let encoded_transaction = include_str!("../../testdata/wallet_connect_vote_witness_contract.json");

        assert!(client.simulate_transaction(SimulationInput::new(encoded_transaction)).await.is_err());
    }
}
