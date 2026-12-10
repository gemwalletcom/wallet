use std::collections::HashMap;

use num_bigint::BigInt;
use primitives::{AssetId, Chain, FeeOption, TransactionFee, TransactionInputType, TransactionLoadInput, TransactionLoadMetadata};

use crate::{
    address::is_implicit_address,
    constants::{FUNGIBLE_TOKEN_FUNCTION_CALL_GAS, ML_DSA_65_KEY_HASH_PREFIX},
    models::{AccountAccessKeyEntry, AccountAccessKeyList, Block, ProtocolConfig},
};

pub fn map_transaction_preload(entry: &AccountAccessKeyEntry, block: &Block) -> TransactionLoadMetadata {
    TransactionLoadMetadata::Near {
        sequence: (entry.access_key.nonce + 1) as u64,
        block_hash: block.header.hash.clone(),
        public_key: entry.public_key.clone(),
    }
}

fn ml_dsa_access_keys(access_keys: AccountAccessKeyList) -> impl Iterator<Item = AccountAccessKeyEntry> {
    access_keys
        .keys
        .into_iter()
        .filter(|entry| entry.public_key.starts_with(ML_DSA_65_KEY_HASH_PREFIX) && entry.access_key.permission.is_full_access())
}

pub(super) fn has_ml_dsa_access_key(access_keys: AccountAccessKeyList) -> bool {
    ml_dsa_access_keys(access_keys).next().is_some()
}

pub(super) fn map_ml_dsa_access_key(access_keys: AccountAccessKeyList) -> Option<AccountAccessKeyEntry> {
    let mut entries = ml_dsa_access_keys(access_keys);
    let entry = entries.next()?;
    entries.next().is_none().then_some(entry)
}

pub(super) fn map_transaction_fee(input: &TransactionLoadInput, destination_address: &str, config: &ProtocolConfig, token_account_creation_deposit: Option<BigInt>) -> TransactionFee {
    let costs = &config.runtime_config.transaction_costs;
    let action_costs = &costs.action_creation_config;

    let asset_id = &input.input_type.get_asset().id;
    let (mut send_gas, execution_gas, options) = if let TransactionInputType::Account { .. } = &input.input_type {
        let send_gas = costs.action_receipt_creation_config.send_sir + action_costs.add_key_cost.full_access_cost.send_sir + action_costs.delete_key_cost.send_sir;
        let execution_gas = costs.action_receipt_creation_config.execution + action_costs.add_key_cost.full_access_cost.execution + action_costs.delete_key_cost.execution;
        (BigInt::from(send_gas), BigInt::from(execution_gas), HashMap::new())
    } else if asset_id.is_token() {
        let sender_is_receiver = asset_id.token_id.as_deref() == Some(input.sender_address.as_str());
        let function_call_count = if token_account_creation_deposit.is_some() { 2u32 } else { 1u32 };
        let send_gas = BigInt::from(costs.action_receipt_creation_config.send_gas(sender_is_receiver)) + BigInt::from(action_costs.function_call_cost.send_gas(sender_is_receiver)) * function_call_count;
        let execution_gas = BigInt::from(costs.action_receipt_creation_config.execution) + BigInt::from(action_costs.function_call_cost.execution) * function_call_count + BigInt::from(FUNGIBLE_TOKEN_FUNCTION_CALL_GAS) * function_call_count;
        let options = token_account_creation_deposit.map(|value| HashMap::from([(FeeOption::TokenAccountCreation, value)])).unwrap_or_default();
        (send_gas, execution_gas, options)
    } else {
        let sender_is_receiver = input.sender_address == destination_address;
        let mut send_gas = BigInt::from(costs.action_receipt_creation_config.send_gas(sender_is_receiver)) + BigInt::from(action_costs.transfer_cost.send_gas(sender_is_receiver));
        let mut execution_gas = BigInt::from(costs.action_receipt_creation_config.execution) + BigInt::from(action_costs.transfer_cost.execution);

        if is_implicit_address(destination_address) {
            send_gas += BigInt::from(action_costs.create_account_cost.send_gas(sender_is_receiver));
            send_gas += BigInt::from(action_costs.add_key_cost.full_access_cost.send_gas(sender_is_receiver));
            execution_gas += BigInt::from(action_costs.create_account_cost.execution);
            execution_gas += BigInt::from(action_costs.add_key_cost.full_access_cost.execution);
        }

        (send_gas, execution_gas, HashMap::new())
    };
    if let TransactionLoadMetadata::Near { public_key, .. } = &input.metadata
        && public_key.starts_with(ML_DSA_65_KEY_HASH_PREFIX)
    {
        send_gas += BigInt::from(costs.ml_dsa_65_verification_cost);
    }

    let current_gas_price = input.gas_price.gas_price();
    let receipt_gas_price = current_gas_price.clone().max(BigInt::from(config.runtime_config.min_gas_purchase_price));
    let fee = &send_gas * &current_gas_price + &execution_gas * receipt_gas_price;
    let gas_limit = &send_gas + &execution_gas;

    TransactionFee::new_gas_price_type(input.gas_price.clone(), fee, gas_limit, options, AssetId::from_chain(Chain::Near))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AccountAccessKey, AccountAccessKeyPermission, Block, BlockHeader};
    use crate::provider::testkit::TEST_ML_DSA_ACCESS_KEY;
    use gem_jsonrpc::types::JsonRpcResult;
    use primitives::testkit::signer_mock::TEST_NEAR_PUBLIC_KEY;
    use primitives::{AccountDataType, Asset, Chain, DateTime, GasPriceType, SwapProvider, TransactionInputType, swap::SwapData};

    #[test]
    fn test_map_transaction_preload() {
        let entry = AccountAccessKeyEntry {
            public_key: TEST_NEAR_PUBLIC_KEY.to_string(),
            access_key: AccountAccessKey {
                nonce: 116479371000026,
                permission: AccountAccessKeyPermission::FullAccess,
            },
        };
        let block = Block {
            header: BlockHeader {
                hash: "F45xbjXiyHn5noj1692RVqeuNC6X232qhKpvvPrv92iz".to_string(),
                height: 12345,
                timestamp: DateTime::default(),
            },
            chunks: vec![],
        };

        let TransactionLoadMetadata::Near { sequence, block_hash, public_key } = map_transaction_preload(&entry, &block) else {
            panic!("Expected Near metadata");
        };
        assert_eq!(sequence, 116479371000027);
        assert_eq!(block_hash, "F45xbjXiyHn5noj1692RVqeuNC6X232qhKpvvPrv92iz");
        assert_eq!(public_key, TEST_NEAR_PUBLIC_KEY);
    }

    #[test]
    fn test_map_ml_dsa_access_key() {
        let access_keys = |response: &str| serde_json::from_str::<JsonRpcResult<AccountAccessKeyList>>(response).unwrap().take().unwrap();

        let entry = map_ml_dsa_access_key(access_keys(include_str!("../../testdata/access_key_list_ml_dsa.json"))).unwrap();

        assert_eq!(entry.public_key, TEST_ML_DSA_ACCESS_KEY);
        assert_eq!(entry.access_key.nonce, 227727504000002);
        assert!(map_ml_dsa_access_key(access_keys(include_str!("../../testdata/access_key_list_full_access.json"))).is_none());
        assert!(has_ml_dsa_access_key(access_keys(include_str!("../../testdata/access_key_list_ml_dsa.json"))));
        assert!(!has_ml_dsa_access_key(access_keys(include_str!("../../testdata/access_key_list_full_access.json"))));
    }

    #[test]
    fn test_map_transaction_fee() {
        let config: ProtocolConfig = serde_json::from_str(include_str!("../../testdata/protocol_config.json")).unwrap();
        let mut input = TransactionLoadInput::mock_near("sender.near", "051d30e6c78c4cf858389d62af5f703275450d318b85ff52a4ac963948cfdf95", "1", 1, "244ZQ9cgj3CQ6bWBdytfrJMuMQ1jdXLFGnr4HhvtCTnM");
        input.gas_price = GasPriceType::regular(BigInt::from(100000000u64));

        let implicit_fee = map_transaction_fee(&input, &input.destination_address, &config, None);
        assert_eq!(implicit_fee.fee, BigInt::from(7607442456250000000000u128));

        input.input_type = TransactionInputType::Swap {
            from_asset: Asset::from_chain(Chain::Near),
            to_asset: Asset::from_chain(Chain::Near),
            swap_data: SwapData::mock_transfer(SwapProvider::NearIntents, "1", "1", "051d30e6c78c4cf858389d62af5f703275450d318b85ff52a4ac963948cfdf95"),
        };
        input.destination_address = input.sender_address.clone();
        let swap_destination = input.input_type.swap_to_address().unwrap();
        let swap_fee = map_transaction_fee(&input, swap_destination, &config, None);
        assert_eq!(swap_fee.fee, implicit_fee.fee);
        assert_eq!(swap_fee.gas_limit, implicit_fee.gas_limit);

        input.input_type = TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Near) };
        input.destination_address = "receiver.near".to_string();
        let named_fee = map_transaction_fee(&input, &input.destination_address, &config, None);
        assert_eq!(named_fee.fee, BigInt::from(245500818750000000000u128));

        let mut ml_dsa_input = input.clone();
        ml_dsa_input.metadata = TransactionLoadMetadata::Near {
            sequence: 1,
            block_hash: "244ZQ9cgj3CQ6bWBdytfrJMuMQ1jdXLFGnr4HhvtCTnM".to_string(),
            public_key: TEST_ML_DSA_ACCESS_KEY.to_string(),
        };
        let ml_dsa_fee = map_transaction_fee(&ml_dsa_input, &ml_dsa_input.destination_address, &config, None);
        assert_eq!(ml_dsa_fee.gas_limit, named_fee.gas_limit + BigInt::from(100_000_000_000u64));
        assert_eq!(ml_dsa_fee.fee, BigInt::from(255500818750000000000u128));

        let mut upgrade_input = input.clone();
        upgrade_input.input_type = TransactionInputType::Account {
            asset: Asset::from_chain(Chain::Near),
            account_type: AccountDataType::Upgrade,
        };
        upgrade_input.destination_address = upgrade_input.sender_address.clone();
        let upgrade_fee = map_transaction_fee(&upgrade_input, &upgrade_input.destination_address, &config, None);
        assert_eq!(upgrade_fee.gas_limit, BigInt::from(609_542_500_000u64));
        assert_eq!(upgrade_fee.fee, BigInt::from(335_248_375_000_000_000_000u128));

        input.input_type = primitives::TransactionInputType::Transfer {
            asset: primitives::Asset::new(primitives::AssetId::from_token(primitives::Chain::Near, "token.near"), "Token".to_string(), "TKN".to_string(), 6, primitives::AssetType::TOKEN),
        };
        let token_fee = map_transaction_fee(&input, &input.destination_address, &config, None);
        assert_eq!(token_fee.gas_limit, BigInt::from(31_196_119_000_000u64));
        assert_eq!(token_fee.fee, BigInt::from(30_918_865_450_000_000_000_000u128));

        let token_account_creation = BigInt::from(1_250_000_000_000_000_000_000u128);
        let token_fee = map_transaction_fee(&input, &input.destination_address, &config, Some(token_account_creation.clone()));
        assert_eq!(token_fee.gas_limit, BigInt::from(62_176_119_000_000u64));
        assert_eq!(token_fee.options.get(&FeeOption::TokenAccountCreation), Some(&token_account_creation));
        assert_eq!(token_fee.fee, BigInt::from(62_968_865_450_000_000_000_000u128));
    }
}
