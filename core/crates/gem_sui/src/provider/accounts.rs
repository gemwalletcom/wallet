#[cfg(feature = "rpc")]
use std::error::Error;

#[cfg(feature = "rpc")]
use async_trait::async_trait;
#[cfg(feature = "rpc")]
use chain_traits::{ChainAccount, ChainAddressStatus, ChainPerpetual, ChainProvider, ChainTraits, ChainTransactionLoad, TransactionFeeEstimates};
use primitives::Chain;
#[cfg(feature = "rpc")]
use primitives::{Asset, TransactionInputType};

#[cfg(feature = "rpc")]
use super::preload::map_transaction_fee_estimates;
use crate::rpc::SuiProvider;

#[cfg(feature = "rpc")]
#[async_trait]
impl ChainTraits for SuiProvider {
    async fn get_transaction_fee_estimates(&self) -> Result<TransactionFeeEstimates, Box<dyn Error + Sync + Send>> {
        let rates = self.get_transaction_fee_rates(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Sui) }).await?;
        Ok(map_transaction_fee_estimates(rates))
    }
}

#[cfg(feature = "rpc")]
impl ChainProvider for SuiProvider {
    fn get_chain(&self) -> Chain {
        Chain::Sui
    }
}

#[cfg(feature = "rpc")]
impl ChainAccount for SuiProvider {}

#[cfg(feature = "rpc")]
impl ChainPerpetual for SuiProvider {}

#[cfg(feature = "rpc")]
impl ChainAddressStatus for SuiProvider {}
