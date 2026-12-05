use super::{
    model::{TransactionArgument, TransactionCommand, TransactionInput, TransactionObject},
    spend::WalletObject,
};
use crate::rpc::mapper::map_function;
use crate::rpc::proto::{FunctionDescriptor, OpenSignature, open_signature::Reference};
use crate::{SuiClient, SuiError, tx_builder::ResolvedObjectInput, types::ObjectInput};
use futures::future::try_join_all;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct MoveFunctionKey {
    package: String,
    module: String,
    function: String,
}

pub(super) async fn input_mutability(client: &SuiClient, commands: &[TransactionCommand]) -> Result<HashMap<usize, bool>, SuiError> {
    let keys = commands
        .iter()
        .filter_map(|command| match command {
            TransactionCommand::MoveCall { move_call } => Some(MoveFunctionKey {
                package: move_call.package.clone(),
                module: move_call.module.clone(),
                function: move_call.function.clone(),
            }),
            _ => None,
        })
        .collect::<HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let cache = get_functions(client, keys).await?;
    let mut mutable_inputs = HashMap::<usize, bool>::new();

    for command in commands {
        let TransactionCommand::MoveCall { move_call } = command else {
            continue;
        };
        let key = MoveFunctionKey {
            package: move_call.package.clone(),
            module: move_call.module.clone(),
            function: move_call.function.clone(),
        };
        let function = cache.get(&key).ok_or_else(|| SuiError::invalid_input("Missing cached Sui Move function signature"))?;
        for (argument, parameter) in move_call.arguments.iter().zip(&function.parameters) {
            if !is_mutable_parameter(parameter) {
                continue;
            }
            if let TransactionArgument::Input { input } = argument {
                mutable_inputs.insert(*input, true);
            }
        }
    }

    Ok(mutable_inputs)
}

async fn get_functions(client: &SuiClient, keys: Vec<MoveFunctionKey>) -> Result<HashMap<MoveFunctionKey, FunctionDescriptor>, SuiError> {
    try_join_all(keys.into_iter().map(|key| async move {
        let function = client
            .get_function(&key.package, &key.module, &key.function)
            .await
            .and_then(map_function)
            .map_err(|err| SuiError::invalid_input(format!("Failed to read Sui Move function signature: {err}")))?;
        Ok((key, function))
    }))
    .await
    .map(|functions| functions.into_iter().collect())
}

pub(super) async fn object_inputs(client: &SuiClient, inputs: &[TransactionInput], input_mutability: &HashMap<usize, bool>) -> Result<(HashMap<usize, ObjectInput>, HashMap<usize, WalletObject>), SuiError> {
    let object_ids = inputs
        .iter()
        .filter_map(|input| match input {
            TransactionInput::UnresolvedObject { object } => Some(object.object_id.clone()),
            TransactionInput::Object {
                object: TransactionObject::ImmOrOwnedObject { object },
            } => Some(object.object_id.clone()),
            TransactionInput::Pure { .. }
            | TransactionInput::Object {
                object: TransactionObject::SharedObject { .. } | TransactionObject::Receiving { .. },
            }
            | TransactionInput::FundsWithdrawal { .. }
            | TransactionInput::UnresolvedPure { .. } => None,
        })
        .collect::<HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let rpc_objects = if object_ids.is_empty() {
        Vec::new()
    } else {
        client
            .get_multiple_objects(object_ids.clone())
            .await
            .map_err(|err| SuiError::invalid_input(format!("Failed to fetch Sui transaction objects: {err}")))?
    };
    let objects = object_ids
        .into_iter()
        .zip(rpc_objects)
        .map(|(object_id, object)| Ok((object_id, ResolvedObjectInput::from_rpc_object(object)?)))
        .collect::<Result<HashMap<_, _>, SuiError>>()?;

    let mut object_inputs = HashMap::new();
    let mut wallet_objects = HashMap::new();
    for (index, input) in inputs.iter().enumerate() {
        let object_id = match input {
            TransactionInput::UnresolvedObject { object } => &object.object_id,
            TransactionInput::Object {
                object: TransactionObject::ImmOrOwnedObject { object },
            } => &object.object_id,
            TransactionInput::Pure { .. }
            | TransactionInput::Object {
                object: TransactionObject::SharedObject { .. } | TransactionObject::Receiving { .. },
            }
            | TransactionInput::FundsWithdrawal { .. }
            | TransactionInput::UnresolvedPure { .. } => continue,
        };
        let resolved = objects.get(object_id).ok_or_else(|| SuiError::invalid_input(format!("Sui object was not returned by RPC: {object_id}")))?;
        if let TransactionInput::UnresolvedObject { .. } = input {
            object_inputs.insert(index, resolved.input(input_mutability.get(&index).copied().unwrap_or(false)));
        }
        if resolved.is_owned() {
            wallet_objects.insert(index, resolved.coin_type().map_or(WalletObject::Other, WalletObject::Coin));
        }
    }
    Ok((object_inputs, wallet_objects))
}

fn is_mutable_parameter(parameter: &OpenSignature) -> bool {
    parameter.reference.and_then(|reference| Reference::try_from(reference).ok()) == Some(Reference::Mutable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_mutable_parameter() {
        let mut parameter = OpenSignature { reference: Some(Reference::Mutable as i32) };
        assert!(is_mutable_parameter(&parameter));

        parameter.reference = Some(Reference::Immutable as i32);
        assert!(!is_mutable_parameter(&parameter));
    }
}
