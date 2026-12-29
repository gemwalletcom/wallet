use std::collections::HashMap;
use std::error::Error;
use std::str::FromStr;
use std::sync::Arc;

use cacher::CacherClient;
use chain_providers::ProviderFactory;
use config_keys::ConfigKey;
use gem_evm::rpc::{EthereumClient, EthereumProvider};
use gem_jsonrpc::JsonRpcClient;
use gem_reqwest::{ReqwestClient, Service, service_user_agent};
use primitives::{ChainType, EVMChain};
use rewards::{AbuseIPDBClient, EvmClientProvider, IpApiClient, IpCheckProvider, TransferRedemptionService, WalletConfig};
use streamer::{ShutdownReceiver, StreamProducer, StreamProducerQueue};

use super::repository::{PostgresRepository, Repository};
use super::{IpSecurityClient, RedemptionRetryConfig, RewardsAbuseChecker, RewardsClient, RewardsConsumer, RewardsEligibilityChecker, RewardsRedemptionClient, RewardsRedemptionConsumer};
use crate::{ConfigCacher, Services};

#[derive(Clone)]
pub struct RewardsJobs {
    repository: Arc<dyn Repository>,
    config: Arc<ConfigCacher>,
    stream_producer: Arc<dyn StreamProducerQueue>,
}

impl RewardsJobs {
    pub fn abuse_checker(&self) -> RewardsAbuseChecker {
        RewardsAbuseChecker::new(self.repository.clone(), self.config.clone(), self.stream_producer.clone())
    }

    pub fn eligibility_checker(&self) -> RewardsEligibilityChecker {
        RewardsEligibilityChecker::new(self.repository.clone(), self.config.clone(), self.stream_producer.clone())
    }
}

impl Services {
    pub async fn ip_security(&self) -> Result<IpSecurityClient, Box<dyn Error + Send + Sync>> {
        let security = &self.settings.security;
        let providers: Vec<Arc<dyn IpCheckProvider>> = vec![
            Arc::new(AbuseIPDBClient::new(security.abuseipdb.url.clone(), security.abuseipdb.key.secret.clone())),
            Arc::new(IpApiClient::new(security.ipapi.url.clone(), security.ipapi.key.secret.clone())),
        ];
        Ok(IpSecurityClient::new(providers, self.cacher().await?))
    }

    pub fn redemption_service(&self) -> Result<TransferRedemptionService, Box<dyn Error + Send + Sync>> {
        let wallets = self
            .settings
            .rewards
            .wallets
            .iter()
            .map(|(chain_type, wallet)| {
                let chain_type = ChainType::from_str(chain_type).map_err(|_| format!("Invalid chain type: {chain_type}"))?;
                Ok((
                    chain_type,
                    WalletConfig {
                        key: wallet.key.clone(),
                        address: wallet.address.clone(),
                    },
                ))
            })
            .collect::<Result<HashMap<_, _>, String>>()?;
        let settings = self.settings.clone();
        let client_provider: EvmClientProvider = Arc::new(move |chain: EVMChain| {
            let client = ReqwestClient::new_with_user_agent(
                ProviderFactory::get_chain_url(chain.to_chain(), &settings),
                gem_reqwest::builder().build().ok()?,
                service_user_agent(Service::Consumer, Some("rewards")),
            );
            Some(EthereumProvider::new_rpc_only(EthereumClient::new(JsonRpcClient::new(client), chain)))
        });
        Ok(TransferRedemptionService::new(wallets, client_provider))
    }

    pub fn rewards(&self, cacher: CacherClient, stream_producer: StreamProducer, ip_security: IpSecurityClient) -> RewardsClient {
        RewardsClient::new(self.rewards_repository(), self.config(), Arc::new(cacher), Arc::new(stream_producer), ip_security, self.pusher())
    }

    pub fn rewards_redemption(&self, stream_producer: StreamProducer) -> RewardsRedemptionClient {
        RewardsRedemptionClient::new(self.rewards_repository(), self.config(), Arc::new(stream_producer))
    }

    pub(crate) fn rewards_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }

    pub async fn rewards_consumer(&self, name: &str, shutdown: ShutdownReceiver) -> Result<RewardsConsumer, Box<dyn Error + Send + Sync>> {
        Ok(RewardsConsumer::new(self.rewards_repository(), Arc::new(self.stream_producer(name, shutdown).await?)))
    }

    pub async fn rewards_redemption_consumer(&self, name: &str, shutdown: ShutdownReceiver) -> Result<RewardsRedemptionConsumer<TransferRedemptionService>, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        let retry_config = RedemptionRetryConfig {
            max_retries: config.get_i64(ConfigKey::RedemptionRetryMaxRetries).await? as u32,
            delay: config.get_duration(ConfigKey::RedemptionRetryDelay).await?,
            errors: config.get_json(ConfigKey::RedemptionRetryErrors).await?,
        };
        let stream_producer = self.stream_producer(name, shutdown).await?;
        Ok(RewardsRedemptionConsumer::new(self.rewards_repository(), Arc::new(self.redemption_service()?), retry_config, Arc::new(stream_producer)))
    }

    pub fn rewards_jobs(&self, stream_producer: StreamProducer) -> RewardsJobs {
        RewardsJobs {
            repository: self.rewards_repository(),
            config: self.config(),
            stream_producer: Arc::new(stream_producer),
        }
    }
}
