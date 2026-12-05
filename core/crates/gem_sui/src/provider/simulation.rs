use std::error::Error;

use async_trait::async_trait;
use chain_traits::{ChainSimulation, ChainToken};
use futures::future::join_all;
use primitives::{Asset, Chain, SimulationBalanceChange, SimulationInput, SimulationResult};

use crate::decode_transaction;
use crate::provider::simulation_mapper::map_simulation_result;
use crate::rpc::SuiProvider;
use crate::rpc::mapper::map_simulated_transaction;
use crate::tx_builder::{finish_transaction_json, is_transaction_json};
use crate::types::Transaction;
use gem_encoding::encode_base64;

#[async_trait]
impl ChainSimulation for SuiProvider {
    async fn simulate_transaction(&self, input: SimulationInput) -> Result<SimulationResult, Box<dyn Error + Send + Sync>> {
        let encoded_transaction = if is_transaction_json(input.encoded_transaction.as_bytes()) {
            let signer = input.signer_address.as_deref().ok_or("Missing Sui transaction signer")?;
            encode_base64(&finish_transaction_json(self, &input.encoded_transaction, signer).await?.tx_data)
        } else {
            input.encoded_transaction
        };
        let transaction: Transaction = decode_transaction(&encoded_transaction).map_err(|error| format!("parse transaction: {error}"))?;
        let sender = transaction.sender.to_string();

        let simulated = map_simulated_transaction(self.simulate_encoded_transaction(&encoded_transaction).await?)?;
        let mut result = map_simulation_result(&sender, &simulated);

        let changes = std::mem::take(&mut result.balance_changes);
        let assets = self.get_balance_change_assets(&changes).await;
        result.balance_changes = SimulationBalanceChange::with_assets(changes, assets);

        Ok(result)
    }
}

impl SuiProvider {
    async fn get_balance_change_assets(&self, changes: &[SimulationBalanceChange]) -> Vec<Option<Asset>> {
        join_all(changes.iter().map(|change| async move {
            match &change.asset_id.token_id {
                None => Some(Asset::from_chain(Chain::Sui)),
                Some(coin_type) => self.get_token_data(coin_type.clone()).await.ok(),
            }
        }))
        .await
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, TEST_ADDRESS_EMPTY, create_sui_test_client};
    use chain_traits::ChainTransactionLoad;
    use num_bigint::BigInt;
    use primitives::{AssetId, GasPriceType, TransactionLoadInput};

    #[tokio::test]
    async fn test_simulate_transaction_native_transfer() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let load = client
            .get_transaction_load(TransactionLoadInput {
                sender_address: TEST_ADDRESS.to_string(),
                destination_address: TEST_ADDRESS_EMPTY.to_string(),
                value: 100_u64.into(),
                gas_price: GasPriceType::regular(client.get_gas_price().await?),
                ..TransactionLoadInput::mock()
            })
            .await?;
        let message = load.metadata.get_message_bytes()?;
        let (encoded_transaction, _) = message.split_once('_').ok_or("Missing Sui digest")?;

        let result = client.simulate_transaction(SimulationInput::new(encoded_transaction.to_string())).await?;

        assert!(result.warnings.is_empty());
        let change = result.balance_changes.iter().find(|change| change.asset_id == AssetId::from_chain(Chain::Sui)).ok_or("missing sender SUI balance change")?;
        assert!(change.value < BigInt::ZERO);
        assert_eq!(change.symbol.as_deref(), Some("SUI"));
        Ok(())
    }

    #[tokio::test]
    async fn test_simulate_transaction_json_without_sender() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let input = SimulationInput {
            encoded_transaction: include_str!("../../testdata/transaction_json_transfer.json").to_string(),
            signer_address: Some(TEST_ADDRESS.to_string()),
        };

        let result = client.simulate_transaction(input).await?;

        let change = result.balance_changes.iter().find(|change| change.asset_id == AssetId::from_chain(Chain::Sui)).ok_or("missing signer SUI balance change")?;
        assert!(change.value < BigInt::from(-1000));
        Ok(())
    }
}
