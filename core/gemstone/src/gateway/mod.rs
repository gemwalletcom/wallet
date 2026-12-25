mod asset_store;
mod chain_factory;
mod error;
mod preferences;

pub(crate) use asset_store::AssetStoreWrapper;
pub use chain_factory::ChainClientFactory;
pub use error::GatewayError;
pub(crate) use error::map_network_error;
pub(crate) use preferences::{PreferencesWrapper, SecureStoreWrapper};

use crate::services::assets::GemAssetStore;
use crate::services::chain::rules as chain_rules;
use crate::services::node::GemNodeCheck;
use crate::services::node::GemNodeService;
use crate::services::preferences::{GemPreferencesStore, GemSecureStore};

use crate::alien::{AlienProvider, AlienRpcProvider, coalescing_provider};
use crate::transaction_state::StatusProvider;
use chain_traits::ChainTraits;
use std::future::Future;
use std::sync::Arc;
use swapper::swapper::GemSwapper as Swapper;
use yielder::Yielder;

use primitives::TransactionInputType;
use primitives::perpetual::{PerpetualAccountPositions, PerpetualData};
use primitives::{
    Asset, AssetBalance, AssetId, BroadcastOptions, Chain, ChartCandleStick, ChartPeriod, ContractCallData, DelegationBase, DelegationValidator, EarnType, FeeRate, Latency, NodeStatus, PerpetualAccountMode, Transaction,
    TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput, TransactionUpdate,
};

#[derive(uniffi::Object)]
pub struct GemGateway {
    chain_factory: Arc<ChainClientFactory>,
    yielder: Yielder,
    status_provider: StatusProvider,
}

impl std::fmt::Debug for GemGateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GemGateway").finish()
    }
}

impl GemGateway {
    pub async fn get_positions(&self, chain: Chain, address: String) -> Result<PerpetualAccountPositions, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_positions(address).await }).await
    }

    pub async fn get_perpetuals_data(&self, chain: Chain) -> Result<Vec<PerpetualData>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_perpetuals_data().await }).await
    }

    pub async fn get_balance_coin(&self, chain: Chain, address: String) -> Result<AssetBalance, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_balance_coin(address).await }).await
    }

    pub async fn get_balance_tokens(&self, chain: Chain, address: String, token_ids: Vec<String>) -> Result<Vec<AssetBalance>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_balance_tokens(address, token_ids).await }).await
    }

    pub async fn get_balance_staking(&self, chain: Chain, address: String) -> Result<Option<AssetBalance>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_balance_staking(address).await }).await
    }

    pub async fn get_public_key(&self, chain: Chain, address: String) -> Result<Option<String>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_public_key(address).await }).await
    }

    pub async fn get_signers(&self, chain: Chain, address: String) -> Result<Vec<String>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_signers(address).await }).await
    }

    pub async fn get_balance_earn(&self, chain: Chain, address: String, token_ids: Vec<String>) -> Result<Vec<AssetBalance>, GatewayError> {
        self.yielder.get_balance(chain, &address, &token_ids).await.map_err(|error| GatewayError::NetworkError { msg: error.to_string() })
    }

    pub async fn get_transaction_update(&self, transaction: Transaction) -> Result<TransactionUpdate, GatewayError> {
        Ok(self.status_provider.get_update(&transaction).await?)
    }

    async fn with_provider<T, F, Fut>(&self, chain: Chain, call: F) -> Result<T, GatewayError>
    where
        F: FnOnce(Arc<dyn ChainTraits>) -> Fut,
        Fut: Future<Output = Result<T, Box<dyn std::error::Error + Send + Sync>>>,
    {
        let provider = self.chain_factory.create(chain)?;
        call(provider).await.map_err(map_network_error)
    }
    pub fn get_earn_providers(&self, asset_id: AssetId) -> Vec<DelegationValidator> {
        self.yielder.get_providers(&asset_id)
    }

    pub async fn get_earn_positions(&self, address: String, asset_id: AssetId) -> Result<Vec<DelegationBase>, GatewayError> {
        self.yielder.get_positions(&address, &asset_id).await.map_err(|error| GatewayError::NetworkError { msg: error.to_string() })
    }
}

impl GemGateway {
    pub async fn get_node_status(&self, chain: Chain, url: &str) -> Result<NodeStatus, GatewayError> {
        let provider = self.chain_factory.create_with_url(chain, url.to_string())?;
        provider.get_nodes_status().await.map_err(map_network_error)
    }

    pub async fn check_node(&self, chain: Chain, url: &str) -> Result<GemNodeCheck, GatewayError> {
        let provider = self.chain_factory.create_with_url(chain, url.to_string())?;
        let (chain_id, status) = futures::try_join!(provider.get_chain_id(), provider.get_nodes_status()).map_err(map_network_error)?;
        if let Some(network_id) = chain_rules::mismatched_network_id(chain, chain_id.as_deref()) {
            return Err(GatewayError::NetworkIdMismatch { chain: chain.to_string(), network_id });
        }
        if let Some(address) = chain_rules::node_verification_address(chain) {
            provider.get_balance_coin(address).await.map_err(map_network_error)?;
        }
        let sync = provider.get_node_status().await.map_err(map_network_error)?;
        Ok(GemNodeCheck {
            url: url.to_string(),
            chain_id,
            latest_block_number: status.latest_block_number,
            is_in_sync: sync.in_sync,
            latency: Latency::from_milliseconds(status.latency_ms),
        })
    }

    pub async fn get_earn_data(&self, asset_id: AssetId, address: String, value: String, earn_type: EarnType) -> Result<ContractCallData, GatewayError> {
        self.yielder.get_data(&asset_id, &address, &value, &earn_type).await.map_err(|error| GatewayError::NetworkError { msg: error.to_string() })
    }
}

#[uniffi::export]
impl GemGateway {
    #[uniffi::constructor]
    pub fn new(provider: Arc<dyn AlienProvider>, nodes: Arc<GemNodeService>, preferences: Arc<dyn GemPreferencesStore>, secure_preferences: Arc<dyn GemSecureStore>, asset_store: Arc<dyn GemAssetStore>) -> Self {
        let provider = coalescing_provider(provider);
        let chain_factory = Arc::new(ChainClientFactory::new(provider.clone(), nodes.clone(), preferences, secure_preferences, asset_store));
        let alien_wrapper = Arc::new(AlienRpcProvider::new(provider, nodes));
        let yielder = Yielder::new(alien_wrapper.clone());
        let swapper = Swapper::new(alien_wrapper);
        let status_provider = StatusProvider::new(chain_factory.clone(), swapper);
        Self { chain_factory, yielder, status_provider }
    }
}

impl GemGateway {
    pub async fn get_staking_validators(&self, chain: Chain, apy: Option<f64>) -> Result<Vec<DelegationValidator>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_staking_validators(apy).await }).await
    }

    pub async fn get_staking_delegation_validators(&self, chain: Chain, address: String) -> Result<Vec<DelegationValidator>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_staking_delegation_validators(address).await }).await
    }

    pub async fn get_staking_delegations(&self, chain: Chain, address: String) -> Result<Vec<DelegationBase>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_staking_delegations(address).await }).await
    }

    pub async fn get_perpetual_account_mode(&self, chain: Chain, address: String) -> Result<PerpetualAccountMode, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_perpetual_account_mode(address).await }).await
    }

    pub async fn get_perpetual_candlesticks(&self, chain: Chain, symbol: String, period: ChartPeriod) -> Result<Vec<ChartCandleStick>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_perpetual_candlesticks(symbol, period).await }).await
    }

    pub async fn get_perpetual_portfolio(&self, chain: Chain, address: String, mode: PerpetualAccountMode) -> Result<primitives::portfolio::PerpetualPortfolio, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_perpetual_portfolio(address, mode).await }).await
    }
}

impl GemGateway {
    pub async fn transaction_broadcast(&self, chain: Chain, data: String, options: BroadcastOptions) -> Result<String, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.transaction_broadcast(data, options).await }).await
    }
    pub async fn get_fee_rates(&self, chain: Chain, input: TransactionInputType) -> Result<Vec<FeeRate>, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_transaction_fee_rates(input.swap_deposit_as_transfer()).await }).await
    }
    pub async fn get_transaction_preload(&self, chain: Chain, input: TransactionPreloadInput) -> Result<TransactionLoadMetadata, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_transaction_preload(input.swap_deposit_as_transfer()).await }).await
    }
    pub async fn get_transaction_load(&self, chain: Chain, input: TransactionLoadInput) -> Result<TransactionLoadData, GatewayError> {
        self.with_provider(chain, |chain_provider| async move { chain_provider.get_transaction_load(input.swap_deposit_as_transfer()).await }).await
    }
    pub async fn get_token_data(&self, chain: Chain, token_id: String) -> Result<Asset, GatewayError> {
        self.with_provider(chain, |provider| async move { provider.get_token_data(token_id).await }).await
    }
    pub fn get_is_token_address(&self, chain: Chain, token_id: String) -> Result<bool, GatewayError> {
        Ok(self.chain_factory.create(chain)?.get_is_token_address(&token_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::assets::testkit::MemoryAssetStore;
    use crate::testkit::{EmptyPreferences, TestAlienProvider};
    use primitives::asset_constants::BASE_USDC_TOKEN_ID;

    #[test]
    fn test_get_node_status_http_404_error() {
        let provider: Arc<dyn AlienProvider> = Arc::new(TestAlienProvider::with_status(404));
        let preferences: Arc<dyn GemPreferencesStore> = Arc::new(EmptyPreferences);
        let secure: Arc<dyn GemSecureStore> = Arc::new(EmptyPreferences);
        let gateway = GemGateway::new(provider, Arc::new(GemNodeService::mock()), preferences.clone(), secure, Arc::new(MemoryAssetStore::default()));

        let result = futures::executor::block_on(gateway.get_node_status(Chain::Bitcoin, "https://httpbin.org/status/404"));

        match result {
            Ok(status) => panic!("expected network error for 404 response, got {:?}", status),
            Err(GatewayError::NetworkError { msg }) => assert_eq!(msg, "HTTP error: status 404"),
            Err(error) => panic!("expected NetworkError, got {error:?}"),
        }
    }

    #[test]
    fn test_get_balance_earn_reports_a_failed_vault_read() {
        let provider: Arc<dyn AlienProvider> = Arc::new(TestAlienProvider::offline());
        let preferences: Arc<dyn GemPreferencesStore> = Arc::new(EmptyPreferences);
        let secure: Arc<dyn GemSecureStore> = Arc::new(EmptyPreferences);
        let gateway = GemGateway::new(provider, Arc::new(GemNodeService::mock()), preferences, secure, Arc::new(MemoryAssetStore::default()));

        let result = futures::executor::block_on(gateway.get_balance_earn(Chain::Base, "0x0000000000000000000000000000000000000001".to_string(), vec![BASE_USDC_TOKEN_ID.to_string()]));

        match result {
            Err(GatewayError::NetworkError { .. }) => {}
            other => panic!("expected NetworkError, got {other:?}"),
        }
    }
}
