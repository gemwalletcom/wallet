use async_trait::async_trait;
use chain_traits::ChainTransactionLoad;
use std::error::Error;

use gem_client::Client;
use primitives::{FeeRate, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput};

use crate::{
    models::rpc::AccountInfo,
    provider::preload_mapper::{map_fee_rates, map_transaction_fee, map_transaction_preload},
    rpc::{XrpClient, client::default_if_account_not_found},
};

impl<C: Client + Clone> XrpClient<C> {
    async fn get_destination_account(&self, destination: Option<&str>) -> Result<Option<AccountInfo>, Box<dyn Error + Send + Sync>> {
        match destination {
            Some(destination) => default_if_account_not_found(self.get_account_info(destination).await.map(|result| result.account_data)),
            None => Ok(None),
        }
    }
}

#[async_trait]
impl<C: Client + Clone> ChainTransactionLoad for XrpClient<C> {
    async fn get_transaction_preload(&self, input: TransactionPreloadInput) -> Result<TransactionLoadMetadata, Box<dyn Error + Send + Sync>> {
        let destination = input.input_type.swap_to_address().or(Some(input.destination_address.as_str())).filter(|address| !address.is_empty());
        let (sender, destination) = futures::try_join!(self.get_account_info(&input.sender_address), self.get_destination_account(destination))?;
        map_transaction_preload(sender, destination.as_ref())
    }

    async fn get_transaction_load(&self, input: TransactionLoadInput) -> Result<TransactionLoadData, Box<dyn Error + Sync + Send>> {
        Ok(TransactionLoadData {
            fee: map_transaction_fee(&input)?,
            metadata: input.metadata,
        })
    }

    async fn get_transaction_fee_rates(&self, input_type: TransactionInputType) -> Result<Vec<FeeRate>, Box<dyn Error + Sync + Send>> {
        Ok(map_fee_rates(&self.get_fees().await?.drops, &input_type)?)
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, create_xrp_test_client};
    use primitives::{AccountDataType, Asset, Chain, FeePriority};

    #[tokio::test]
    async fn test_xrp_get_transaction_fee_rates() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_xrp_test_client();

        let rates = client.get_transaction_fee_rates(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Xrp) }).await?;

        assert_eq!(rates.iter().map(|rate| rate.priority).collect::<Vec<_>>(), vec![FeePriority::Normal, FeePriority::Fast]);
        assert!(rates[0].gas_price_type.gas_price() < rates[1].gas_price_type.gas_price());
        Ok(())
    }

    #[tokio::test]
    async fn test_xrp_get_transaction_preload_activation() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_xrp_test_client();
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Account {
                asset: Asset::from_chain(Chain::Xrp),
                account_type: AccountDataType::Activate,
            },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: String::new(),
            references: vec![],
        };

        let metadata = client.get_transaction_preload(input).await?;

        assert!(metadata.get_sequence()? > 0);
        assert!(!metadata.get_is_destination_address_exist()?);
        Ok(())
    }
}
