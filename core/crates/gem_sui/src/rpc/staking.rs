use std::{error::Error, str::FromStr};

use crate::types::Address;

use super::client::{PATH_LIST_OWNED_OBJECTS, PATH_SIMULATE_TRANSACTION, SuiClient};
use super::proto::{
    self as proto, Argument, FieldMask, Input, ListOwnedObjectsRequest, ListOwnedObjectsResponse, MoveCall, ProgrammableTransaction, SimulateTransactionRequest, SimulateTransactionResponse, Transaction as GrpcTransaction,
    TransactionChecks, TransactionKind, WithMut,
};
use crate::{SUI_SYSTEM_ID, sui_system_package_address, sui_system_state_object_id};

const STAKED_SUI_TYPE: &str = "0x3::staking_pool::StakedSui";

impl SuiClient {
    pub(crate) async fn list_staked_sui(&self, address: &str) -> Result<Vec<proto::Object>, Box<dyn Error + Send + Sync>> {
        let address = Address::from_str(address)?;
        let mut request = ListOwnedObjectsRequest {
            owner: Some(address.to_string()),
            page_size: Some(500),
            read_mask: Some(FieldMask::from_path_string("contents")),
            object_type: Some(STAKED_SUI_TYPE.to_string()),
            ..Default::default()
        };
        let mut objects = Vec::new();

        loop {
            let response: ListOwnedObjectsResponse = self.grpc_unary(PATH_LIST_OWNED_OBJECTS, request.clone()).await?;
            objects.extend(response.objects);
            if response.next_page_token.is_none() {
                break;
            }
            request.page_token = response.next_page_token;
        }

        Ok(objects)
    }

    pub(crate) async fn simulate_rewards(&self, staked_sui_ids: &[Address]) -> Result<SimulateTransactionResponse, Box<dyn Error + Send + Sync>> {
        let mut ptb = ProgrammableTransaction {
            inputs: vec![Input::object_id(sui_system_state_object_id())],
            ..Default::default()
        };
        let system_object = Argument::new_input(0);

        for id in staked_sui_ids {
            let staked_sui = Argument::new_input(ptb.inputs.len() as u16);
            ptb.inputs.push(Input::object_id(id));
            ptb.commands
                .push(MoveCall::from_parts(sui_system_package_address(), SUI_SYSTEM_ID, "calculate_rewards", vec![system_object, staked_sui]).into());
        }

        self.simulate_staking_transaction(ptb).await
    }

    pub(crate) async fn simulate_validator_addresses(&self, pool_ids: &[Address]) -> Result<SimulateTransactionResponse, Box<dyn Error + Send + Sync>> {
        let mut ptb = ProgrammableTransaction {
            inputs: vec![Input::object_id(sui_system_state_object_id())],
            ..Default::default()
        };
        let system_object = Argument::new_input(0);

        for id in pool_ids {
            let pool_id = Argument::new_input(ptb.inputs.len() as u16);
            ptb.inputs.push(Input::pure(id.into_inner().to_vec()));
            ptb.commands
                .push(MoveCall::from_parts(sui_system_package_address(), SUI_SYSTEM_ID, "validator_address_by_pool_id", vec![system_object, pool_id]).into());
        }

        self.simulate_staking_transaction(ptb).await
    }

    async fn simulate_staking_transaction(&self, ptb: ProgrammableTransaction) -> Result<SimulateTransactionResponse, Box<dyn Error + Send + Sync>> {
        let transaction = GrpcTransaction::from_kind(TransactionKind::programmable_transaction(ptb), "0x0");
        let request = SimulateTransactionRequest::new(transaction).with(|request| {
            request.read_mask = Some(FieldMask::from_paths(["command_outputs.return_values.value", "transaction.effects.status"]));
            request.checks = Some(TransactionChecks::Disabled);
        });
        self.grpc_unary(PATH_SIMULATE_TRANSACTION, request).await
    }
}
