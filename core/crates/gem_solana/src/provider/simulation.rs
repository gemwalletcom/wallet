use std::{collections::HashSet, error::Error};

use async_trait::async_trait;
use chain_traits::{ChainSimulation, ChainToken};
use futures::future::join_all;
use gem_client::Client;
use num_bigint::BigInt;
use primitives::{Asset, OptionStringExt, SimulationBalanceChange, SimulationInput, SimulationResult, SimulationWarning};

use crate::{
    Pubkey, STAKE_PROGRAM_ID, SYSTEM_PROGRAM_ID, TOKEN_PROGRAM, TOKEN_PROGRAM_2022, VersionedTransaction, VersionedTransactionExt, decode_transaction,
    models::{AccountData, ControlledAccount},
    provider::{account_control_mapper::map_authority_changes, simulation_mapper::map_simulation_result},
    rpc::SolanaProvider,
    try_decode_transaction,
};

const CONTROL_PROGRAMS: [&str; 3] = [TOKEN_PROGRAM, TOKEN_PROGRAM_2022, STAKE_PROGRAM_ID];

#[async_trait]
impl<C: Client + Clone> ChainSimulation for SolanaProvider<C> {
    async fn simulate_transaction(&self, input: SimulationInput) -> Result<SimulationResult, Box<dyn Error + Send + Sync>> {
        let transaction = decode_transaction(&input.encoded_transaction).map_err(|error| format!("parse transaction: {error}"))?;
        let mut result = self.simulate_changes(&transaction, &input).await?;
        let assets = self.get_balance_change_assets(&result.balance_changes).await;
        for (change, (name, symbol)) in result.balance_changes.iter_mut().zip(assets) {
            change.name = name;
            change.symbol = symbol;
        }
        Ok(result)
    }

    fn grants_authority(&self, encoded_transaction: &str) -> bool {
        try_decode_transaction(encoded_transaction).is_none_or(|transaction| transaction.grants_authority())
    }
}

impl<C: Client + Clone> SolanaProvider<C> {
    async fn simulate_changes(&self, transaction: &VersionedTransaction, input: &SimulationInput) -> Result<SimulationResult, Box<dyn Error + Send + Sync>> {
        let account_keys: Vec<String> = transaction.account_keys().iter().map(ToString::to_string).collect();
        let signer_address = input.signer_address.as_deref().non_empty();
        let signer_addresses = match signer_address {
            Some(signer_address) => HashSet::from([signer_address.to_string()]),
            None => account_keys.iter().take(transaction.num_required_signatures() as usize).cloned().collect(),
        };

        let simulation = self.simulate_encoded_transaction(&input.encoded_transaction, signer_address.map(String::from).into_iter().collect()).await?.value;
        let loaded_addresses = simulation.loaded_addresses.iter().flat_map(|addresses| addresses.writable.iter().chain(&addresses.readonly));
        let all_keys: Vec<String> = account_keys.iter().chain(loaded_addresses).cloned().collect();
        let has_all_keys = all_keys.len() == account_keys.len() + transaction.lookup_address_count();
        let pays_fee = account_keys.first().map(String::as_str) == signer_address;
        let fee = simulation.fee.filter(|_| pays_fee).unwrap_or_default();
        let succeeded = simulation.err.is_none();
        let result = map_simulation_result(&account_keys, &signer_addresses, simulation);

        match signer_address {
            Some(signer_address) if succeeded && (!has_all_keys || all_keys.iter().any(|key| CONTROL_PROGRAMS.contains(&key.as_str()))) => {
                let wallet = Pubkey::from_base58(signer_address)?;
                let control = match has_all_keys {
                    true => self.get_account_control(&input.encoded_transaction, &wallet, all_keys).await,
                    false => Err("simulation returned no loaded addresses".into()),
                };
                Ok(match control {
                    Ok((before, after)) => map_authority_changes(&wallet, &before, &after).apply_to(result, self.get_chain(), BigInt::from(fee)),
                    Err(_) => result.prepend_warnings(vec![SimulationWarning::execution_error("Unable to verify token approvals and stake")]),
                })
            }
            Some(_) | None => Ok(result),
        }
    }

    async fn get_account_control(&self, encoded_transaction: &str, wallet: &Pubkey, account_keys: Vec<String>) -> Result<(Vec<Option<ControlledAccount>>, Vec<Option<ControlledAccount>>), Box<dyn Error + Send + Sync>> {
        let wallet_address = wallet.to_base58();
        let addresses: Vec<String> = account_keys.into_iter().filter(|key| *key != wallet_address).collect();
        let accounts = self.get_multiple_accounts_slice(addresses.clone(), ControlledAccount::CONTROL_SLICE).await?.value;
        if accounts.len() != addresses.len() {
            return Err("node returned too few accounts".into());
        }
        let (addresses, before): (Vec<String>, Vec<Option<AccountData>>) = addresses
            .into_iter()
            .zip(accounts)
            .filter(|(_, account)| account.as_ref().is_none_or(|account| account.owner == SYSTEM_PROGRAM_ID || CONTROL_PROGRAMS.contains(&account.owner.as_str())))
            .unzip();
        let simulation = self.simulate_encoded_transaction(encoded_transaction, addresses).await?.value;
        let after = simulation.accounts.filter(|accounts| simulation.err.is_none() && accounts.len() == before.len()).ok_or("simulation returned no accounts")?;
        let controlled = |accounts: Vec<Option<AccountData>>| accounts.iter().map(|account| ControlledAccount::decode(account.as_ref()?, wallet)).collect();
        Ok((controlled(before), controlled(after)))
    }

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
    use crate::{Pubkey, USDC_TOKEN_MINT, testkit::MockSimulationNode, types::MessageAddressTableLookup};
    use primitives::{AssetId, Chain, SimulationHeader};

    #[tokio::test]
    async fn test_simulate_transaction_reviews_an_approval_the_transaction_leaves() {
        let result = MockSimulationNode::default().simulate_approval().await.unwrap();

        assert_eq!(
            result.header,
            Some(SimulationHeader {
                asset_id: AssetId::from_token(Chain::Solana, USDC_TOKEN_MINT),
                value: None,
                is_unlimited: true,
            })
        );
        assert!(result.is_verified());
    }

    #[tokio::test]
    async fn test_simulate_transaction_says_when_it_cannot_verify() {
        let error = Some("\"AccountNotFound\"");
        for node in [
            MockSimulationNode {
                first_simulation: error,
                ..MockSimulationNode::default()
            },
            MockSimulationNode {
                first_simulation: None,
                ..MockSimulationNode::default()
            },
            MockSimulationNode {
                second_simulation_error: error,
                ..MockSimulationNode::default()
            },
            MockSimulationNode {
                accounts_before: 0,
                ..MockSimulationNode::default()
            },
            MockSimulationNode {
                accounts_before: 1,
                ..MockSimulationNode::default()
            },
            MockSimulationNode {
                lookups: vec![MessageAddressTableLookup::new(Pubkey::mock(4), vec![0], vec![])],
                ..MockSimulationNode::default()
            },
        ] {
            assert!(node.simulate_approval().await.is_none_or(|result| !result.is_verified()));
        }
    }
}
