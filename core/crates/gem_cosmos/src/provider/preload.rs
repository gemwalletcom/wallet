use async_trait::async_trait;
use chain_traits::ChainTransactionLoad;
use std::error::Error;

use gem_client::Client;
use num_bigint::BigInt;
use primitives::{FeeRate, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput, chain_cosmos::CosmosChain};

use crate::{
    constants::default_base_fee,
    models::{Account, BaseFeeResponse, InjectiveAccount, InjectiveBaseFeeResponse},
    provider::{
        preload_mapper::calculate_transaction_fee,
        state_mapper::{calculate_fee_rates, map_transfer_fee},
    },
    rpc::client::CosmosClient,
};

#[async_trait]
impl<C: Client> ChainTransactionLoad for CosmosClient<C> {
    async fn get_transaction_preload(&self, input: TransactionPreloadInput) -> Result<TransactionLoadMetadata, Box<dyn Error + Sync + Send>> {
        let account = match self.chain {
            CosmosChain::Injective => self.get_account_info::<InjectiveAccount>(&input.sender_address).await?.account.base_account,
            CosmosChain::Cosmos | CosmosChain::Osmosis | CosmosChain::Celestia | CosmosChain::Thorchain | CosmosChain::Mayachain | CosmosChain::Sei | CosmosChain::Noble => {
                self.get_account_info::<Account>(&input.sender_address).await?.account
            }
        };
        Ok(TransactionLoadMetadata::Cosmos {
            account_number: account.account_number,
            sequence: account.sequence,
            chain_id: self.get_chain().as_chain().network_id().to_string(),
        })
    }

    async fn get_transaction_load(&self, input: TransactionLoadInput) -> Result<TransactionLoadData, Box<dyn Error + Sync + Send>> {
        let fee = calculate_transaction_fee(&input.input_type, self.get_chain(), &input.gas_price)?;
        Ok(TransactionLoadData { fee, metadata: input.metadata })
    }

    async fn get_transaction_fee_rates(&self, _input_type: TransactionInputType) -> Result<Vec<FeeRate>, Box<dyn Error + Sync + Send>> {
        let base_fee = match self.chain {
            CosmosChain::Cosmos => map_transfer_fee(&self.get_feemarket_gas_price().await?.price.amount)?,
            CosmosChain::Osmosis => map_transfer_fee(&self.get_base_fee::<BaseFeeResponse>().await?.base_fee)?,
            CosmosChain::Injective => map_transfer_fee(&self.get_base_fee::<InjectiveBaseFeeResponse>().await?.base_fee.base_fee)?,
            CosmosChain::Celestia | CosmosChain::Sei | CosmosChain::Noble | CosmosChain::Thorchain | CosmosChain::Mayachain => BigInt::from(default_base_fee(self.chain)),
        };
        Ok(calculate_fee_rates(self.get_chain(), base_fee))
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use chain_traits::ChainTransactionLoad;
    use num_bigint::BigInt;
    use primitives::{Asset, TransactionInputType, chain_cosmos::CosmosChain};

    use crate::provider::testkit::create_test_client;

    #[tokio::test]
    async fn test_get_transaction_fee_rates() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        for chain in [CosmosChain::Cosmos, CosmosChain::Osmosis, CosmosChain::Injective] {
            let input_type = TransactionInputType::Transfer { asset: Asset::from_chain(chain.as_chain()) };
            let rates = create_test_client(chain).get_transaction_fee_rates(input_type).await?;

            assert!(rates.iter().all(|rate| rate.gas_price_type.gas_price() > BigInt::ZERO));
        }

        Ok(())
    }
}
