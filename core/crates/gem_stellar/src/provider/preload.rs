use async_trait::async_trait;
use chain_traits::ChainTransactionLoad;
use futures::future::OptionFuture;
use std::error::Error;

use gem_client::Client;
use primitives::{FeePriority, FeeRate, GasPriceType, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput};

use crate::{
    models::{Account, AccountEmpty, AccountResult},
    provider::preload_mapper::{map_destination_exists, map_transaction_load},
    rpc::client::StellarClient,
};

#[async_trait]
impl<C: Client> ChainTransactionLoad for StellarClient<C> {
    async fn get_transaction_preload(&self, input: TransactionPreloadInput) -> Result<TransactionLoadMetadata, Box<dyn Error + Sync + Send>> {
        let destination = input.input_type.swap_to_address().or(Some(input.destination_address.as_str())).filter(|address| !address.is_empty());
        let destination_account = OptionFuture::from(destination.map(|address| self.get_account::<AccountEmpty>(address.to_string())));
        let (sender_account, destination_account) = futures::join!(self.get_account::<Account>(input.sender_address.clone()), destination_account);
        match sender_account? {
            AccountResult::Found(account) => Ok(TransactionLoadMetadata::Stellar {
                sequence: account.sequence + 1,
                is_destination_address_exist: map_destination_exists(destination_account.transpose()?),
            }),
            AccountResult::NotFound => Err("Sender account not found".into()),
        }
    }

    async fn get_transaction_load(&self, input: TransactionLoadInput) -> Result<TransactionLoadData, Box<dyn Error + Sync + Send>> {
        map_transaction_load(input)
    }

    async fn get_transaction_fee_rates(&self, _input_type: TransactionInputType) -> Result<Vec<FeeRate>, Box<dyn Error + Sync + Send>> {
        let fees = self.get_fees().await?;
        Ok(vec![
            FeeRate::new(FeePriority::Normal, GasPriceType::regular(fees.fee_charged.min)),
            FeeRate::new(FeePriority::Fast, GasPriceType::regular(fees.fee_charged.p95 * 2)),
        ])
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, TEST_EMPTY_ADDRESS, create_test_client};
    use num_bigint::BigUint;
    use primitives::{AccountDataType, Asset, Chain, TransactionInputType, TransactionPreloadInput};

    #[tokio::test]
    async fn test_stellar_get_transaction_preload() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();

        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Stellar) },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_ADDRESS.to_string(),
            references: vec![],
        };

        let metadata = client.get_transaction_preload(input).await?;

        assert!(metadata.get_sequence()? > 0);
        assert!(metadata.get_is_destination_address_exist()?);

        Ok(())
    }

    #[tokio::test]
    async fn test_stellar_get_transaction_preload_activation() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Account {
                asset: Asset::from_chain(Chain::Stellar),
                account_type: AccountDataType::Activate,
            },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: String::new(),
            references: vec![],
        };

        let metadata = client.get_transaction_preload(input).await?;

        assert!(!metadata.get_is_destination_address_exist()?);
        Ok(())
    }

    #[tokio::test]
    async fn test_stellar_get_transaction_preload_empty_address() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();

        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Stellar) },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_EMPTY_ADDRESS.to_string(),
            references: vec![],
        };

        let metadata = client.get_transaction_preload(input).await?;

        assert!(metadata.get_sequence()? > 0);
        assert!(!metadata.get_is_destination_address_exist()?);

        Ok(())
    }

    #[tokio::test]
    async fn test_stellar_get_transaction_load() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();

        let preload_input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Stellar) },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_ADDRESS.to_string(),
            references: vec![],
        };

        let metadata = client.get_transaction_preload(preload_input).await?;

        let load_input = TransactionLoadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Stellar) },
            sender_address: TEST_ADDRESS.to_string(),
            sender_public_key: None,
            destination_address: TEST_ADDRESS.to_string(),
            value: BigUint::from(1000000u64),
            gas_price: primitives::GasPriceType::regular(100),
            memo: None,
            is_max_value: false,
            metadata,
        };

        let load_data = client.get_transaction_load(load_input).await?;

        assert!(load_data.fee.fee > num_bigint::BigInt::from(0));
        assert!(load_data.metadata.get_sequence()? > 0);

        Ok(())
    }

    #[tokio::test]
    async fn test_stellar_get_transaction_load_empty_destination() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();

        let preload_input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Stellar) },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_EMPTY_ADDRESS.to_string(),
            references: vec![],
        };

        let metadata = client.get_transaction_preload(preload_input).await?;

        let load_input = TransactionLoadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Stellar) },
            sender_address: TEST_ADDRESS.to_string(),
            sender_public_key: None,
            destination_address: TEST_EMPTY_ADDRESS.to_string(),
            value: BigUint::from(15000000u64),
            gas_price: primitives::GasPriceType::regular(100),
            memo: None,
            is_max_value: false,
            metadata,
        };

        let load_data = client.get_transaction_load(load_input).await?;

        assert_eq!(load_data.fee.fee, num_bigint::BigInt::from(100));
        assert!(load_data.metadata.get_sequence()? > 0);

        Ok(())
    }
}
