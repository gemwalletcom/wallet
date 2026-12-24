use super::{
    model::{Actions, AsgardVault, ErrorResponse, InboundAddress, QuoteSwapRequest, QuoteSwapResponse, TransactionStatus},
    target::ThorChainTarget,
};
use crate::SwapperError;
use gem_client::{Client, ClientError, ClientExt};
use std::fmt::Debug;

#[derive(Clone, Debug)]
pub struct ThorChainSwapClient<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    client: C,
}

impl<C> ThorChainSwapClient<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    pub fn new(client: C) -> Self {
        Self { client }
    }

    pub async fn get_quote(&self, request: QuoteSwapRequest) -> Result<QuoteSwapResponse, SwapperError> {
        self.client.get_or_error::<_, ErrorResponse>(ThorChainTarget::Quote(request)).await.map_err(SwapperError::from)
    }

    pub async fn get_inbound_addresses(&self) -> Result<Vec<InboundAddress>, SwapperError> {
        self.client.get(ThorChainTarget::InboundAddresses).await.map_err(SwapperError::from)
    }

    pub async fn get_asgard_vaults(&self) -> Result<Vec<AsgardVault>, SwapperError> {
        self.client.get(ThorChainTarget::AsgardVaults).await.map_err(SwapperError::from)
    }

    pub async fn get_transaction_status(&self, hash: &str) -> Result<Option<TransactionStatus>, SwapperError> {
        match self.client.get_or_error::<_, ErrorResponse>(ThorChainTarget::TransactionStatus(hash.to_string())).await {
            Ok(response) => Ok(Some(response)),
            Err(ClientError::Http { body: Some(error), .. }) if error.is_transaction_not_found() => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn get_actions(&self, hash: &str) -> Result<Actions, SwapperError> {
        self.client.get(ThorChainTarget::Actions(hash.to_string())).await.map_err(SwapperError::from)
    }
}
