use std::{collections::HashSet, error::Error};

use async_trait::async_trait;
use chain_traits::{ChainSimulation, ChainToken};
use futures::future::join_all;
use gem_client::Client;
use gem_encoding::decode_base64;
use primitives::{Asset, OptionStringExt, SimulationBalanceChange, SimulationInput, SimulationResult, SimulationWarning};

use crate::{
    Pubkey, VersionedTransaction, VersionedTransactionExt,
    provider::{
        approval_mapper::{UNVERIFIED_APPROVAL, map_token_approvals},
        simulation_mapper::map_simulation_result,
    },
    rpc::SolanaProvider,
};

#[async_trait]
impl<C: Client + Clone> ChainSimulation for SolanaProvider<C> {
    async fn simulate_transaction(&self, input: SimulationInput) -> Result<SimulationResult, Box<dyn Error + Send + Sync>> {
        let bytes = decode_base64(&input.encoded_transaction)?;
        let transaction = VersionedTransaction::deserialize_with_version(&bytes).map_err(|error| format!("parse transaction: {error}"))?;
        let account_keys: Vec<String> = transaction.account_keys().iter().map(ToString::to_string).collect();
        let signer_address = input.signer_address.as_deref().non_empty();
        let signer_addresses = match signer_address {
            Some(signer_address) => HashSet::from([signer_address.to_string()]),
            None => transaction.account_keys().iter().take(transaction.num_required_signatures() as usize).map(ToString::to_string).collect(),
        };

        let wallet = signer_address.and_then(|address| Pubkey::from_base58(address).ok());
        let approvals = wallet.map(|wallet| transaction.token_approvals(&wallet)).unwrap_or_default();

        let simulation = self.simulate_encoded_transaction(&input.encoded_transaction, signer_address).await.map(|simulation| simulation.value);
        let (result, token_balances) = match simulation {
            Ok(simulation) if simulation.err.is_none() || approvals.is_empty() => {
                let token_balances = [&simulation.pre_token_balances, &simulation.post_token_balances].into_iter().flatten().flatten().cloned().collect();
                (map_simulation_result(&account_keys, &signer_addresses, simulation), token_balances)
            }
            Err(error) if approvals.is_empty() => return Err(error.into()),
            Ok(_) | Err(_) => (SimulationResult::new(vec![SimulationWarning::validation_error(UNVERIFIED_APPROVAL)], vec![]), vec![]),
        };
        let mut result = map_token_approvals(result, approvals, &token_balances);

        let assets = self.get_balance_change_assets(&result.balance_changes).await;
        for (change, (name, symbol)) in result.balance_changes.iter_mut().zip(assets) {
            change.name = name;
            change.symbol = symbol;
        }
        Ok(result)
    }
}

impl<C: Client + Clone> SolanaProvider<C> {
    async fn get_balance_change_assets(&self, changes: &[SimulationBalanceChange]) -> Vec<(Option<String>, Option<String>)> {
        join_all(changes.iter().map(|change| async move {
            match &change.asset_id.token_id {
                None => {
                    let asset = Asset::from_chain(self.get_chain());
                    (Some(asset.name), Some(asset.symbol))
                }
                Some(mint) => match self.get_token_data(mint.clone()).await {
                    Ok(asset) => (Some(asset.name), Some(asset.symbol)),
                    Err(_) => (None, None),
                },
            }
        }))
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CompiledInstruction, SolanaClient, USDC_TOKEN_MINT,
        instructions::program_ids::token_program,
        testkit::{mock_v0_transaction, test_wallet_pubkey},
    };
    use gem_client::testkit::MockClient;
    use gem_encoding::encode_base64;
    use gem_jsonrpc::JsonRpcClient;
    use primitives::{AssetId, Chain, SimulationHeader, SimulationPayloadFieldKind, SimulationSeverity, SimulationWarningType};

    fn approve() -> CompiledInstruction {
        CompiledInstruction::mock(2, vec![1, 3, 0], [vec![4], u64::MAX.to_le_bytes().to_vec()].concat())
    }

    fn approve_checked() -> CompiledInstruction {
        CompiledInstruction::mock(2, vec![1, 1, 3, 0], [vec![13], u64::MAX.to_le_bytes().to_vec(), vec![6]].concat())
    }

    async fn simulate_approvals(response: &'static str, approvals: Vec<CompiledInstruction>) -> SimulationResult {
        let wallet = test_wallet_pubkey();
        let spender = Pubkey::from_base58("9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM").unwrap();
        let transaction = mock_v0_transaction(vec![wallet, Pubkey::mock(2), token_program(), spender], approvals, vec![]);
        SolanaProvider::new(SolanaClient::new(JsonRpcClient::new(MockClient::new().with_post(|_, _| Ok(response.as_bytes().to_vec())))))
            .simulate_transaction(SimulationInput {
                encoded_transaction: encode_base64(&transaction.serialize().unwrap()),
                signer_address: Some(wallet.to_base58()),
            })
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn test_simulate_transaction_reviews_a_token_approval() {
        let simulated = r#"{"id":1,"result":{"value":{"err":null,"preTokenBalances":[{"accountIndex":1,"mint":"EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v","owner":"","uiTokenAmount":{"amount":"5","decimals":6}}]}}}"#;

        let result = simulate_approvals(simulated, vec![approve()]).await;
        assert_eq!(
            result.header,
            Some(SimulationHeader {
                asset_id: AssetId::from_token(Chain::Solana, USDC_TOKEN_MINT),
                value: None,
                is_unlimited: true,
            })
        );
        assert_eq!(result.warnings, vec![SimulationWarning::new(SimulationSeverity::Warning, SimulationWarningType::ExternallyOwnedSpender, None)]);
    }

    #[tokio::test]
    async fn test_simulate_transaction_keeps_every_approval_when_tokens_also_leave() {
        let simulated =
            r#"{"id":1,"result":{"value":{"err":null,"preTokenBalances":[{"accountIndex":1,"mint":"EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v","owner":"WALLET","uiTokenAmount":{"amount":"5","decimals":6}}],"postTokenBalances":[]}}}"#;
        let simulated: &'static str = simulated.replace("WALLET", &test_wallet_pubkey().to_base58()).leak();

        let one = simulate_approvals(simulated, vec![approve()]).await;
        assert!(one.header.unwrap().is_unlimited, "the approval heads the review, not the tokens sent");
        assert_eq!(one.balance_changes.len(), 1);

        let two = simulate_approvals(simulated, vec![approve(), approve()]).await;
        assert_eq!(two.header, None, "a header would hide the amounts of the approvals");
        assert_eq!(two.payload.iter().filter(|field| field.kind == SimulationPayloadFieldKind::Value).count(), 2);
        assert_eq!(two.balance_changes.len(), 1);
    }

    #[tokio::test]
    async fn test_simulate_transaction_stops_an_unverified_approval() {
        let unverified = vec![SimulationWarning::validation_error(UNVERIFIED_APPROVAL)];
        let unknown_token = r#"{"id":1,"result":{"value":{"err":null}}}"#;
        let failed = r#"{"id":1,"result":{"value":{"err":{"InstructionError":[0,"InvalidArgument"]}}}}"#;
        let unavailable = r#"{"id":1,"error":{"code":-32603,"message":"unavailable"}}"#;

        assert_eq!(simulate_approvals(unknown_token, vec![approve()]).await.warnings, unverified);
        for response in [failed, unavailable] {
            assert_eq!(simulate_approvals(response, vec![approve_checked()]).await.warnings, unverified);
        }
    }
}
