use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use config_keys::ConfigKey;
use gem_reqwest::{Service, service_user_agent};
use primitives::{Chain, SwapProvider};
use streamer::{StreamProducer, StreamProducerQueue};
use swapper::swapper::GemSwapper;

use super::repository::{PostgresRepository, Repository};
use super::{
    AddressDetailsClient, AddressNamesClient, CheckSchedule, FetchAddressTransactionsConsumer, FetchAddressTransactionsConsumerConfig, FetchBlocksConsumer, FetchTransactionConsumer, InTransitUpdater, ParserStateService,
    PendingTransactionsUpdater, PendingTransactionsUpdaterConfig, StorePendingTransactionsConsumer, StoreTransactionsConsumer, StoreTransactionsConsumerConfig, StoreTransactionsPerpetualsConsumer, StoreTransactionsSwapsConsumer,
    SwapVaultAddressClient, TransactionQueue, TransactionQueueMetrics, TransactionStoreMetrics, TransactionsClient, VaultAddressesUpdater, WalletStreamConsumer,
};
use crate::Services;
use crate::notifications::Pusher;

#[derive(Clone)]
pub struct TransactionJobs {
    in_transit_updater: Arc<InTransitUpdater>,
    pending_updater: Arc<PendingTransactionsUpdater>,
    swapper: Arc<GemSwapper>,
    vault_addresses: CacherClient,
}

impl TransactionJobs {
    pub fn in_transit_updater(&self) -> Arc<InTransitUpdater> {
        self.in_transit_updater.clone()
    }

    pub fn pending_updater(&self) -> Arc<PendingTransactionsUpdater> {
        self.pending_updater.clone()
    }

    pub fn vault_addresses_updater(&self) -> VaultAddressesUpdater {
        VaultAddressesUpdater::new(self.swapper.clone(), self.vault_addresses.clone())
    }

    pub fn vault_address_providers(&self) -> Vec<SwapProvider> {
        self.swapper.cross_chain_providers()
    }
}

impl Services {
    pub fn transactions(&self) -> TransactionsClient {
        TransactionsClient::new(self.transactions_repository())
    }

    pub fn address_names(&self) -> AddressNamesClient {
        AddressNamesClient::new(self.transactions_repository(), self.config())
    }

    pub fn address_details(&self, user_agent: &str) -> AddressDetailsClient {
        AddressDetailsClient::new(self.transactions_repository(), self.config(), self.chain(user_agent))
    }

    pub(crate) fn transactions_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }

    pub fn parser_state(&self, chain: Chain) -> ParserStateService {
        ParserStateService::new(chain, self.transactions_repository())
    }

    pub async fn parser_chains(&self) -> Result<Vec<Chain>, Box<dyn Error + Send + Sync>> {
        Ok(self.transactions_repository().get_parser_states().await?.into_iter().map(|state| state.chain).collect())
    }

    pub fn fetch_blocks_consumer(&self, chain: Chain, user_agent: &str, stream_producer: StreamProducer) -> FetchBlocksConsumer {
        FetchBlocksConsumer::new(self.chain_providers_for(chain, user_agent), Arc::new(stream_producer))
    }

    pub async fn fetch_address_transactions_consumer(&self, chain: Chain, user_agent: &str, stream_producer: StreamProducer) -> Result<FetchAddressTransactionsConsumer, Box<dyn Error + Send + Sync>> {
        Ok(FetchAddressTransactionsConsumer::new(
            self.chain_providers_for(chain, user_agent),
            Arc::new(stream_producer),
            self.cacher().await?,
            FetchAddressTransactionsConsumerConfig::read(&self.config(), chain).await?,
        ))
    }

    pub async fn fetch_transaction_consumer(&self, chain: Chain, user_agent: &str, stream_producer: StreamProducer) -> Result<FetchTransactionConsumer, Box<dyn Error + Send + Sync>> {
        Ok(FetchTransactionConsumer::new(
            self.chain_providers_for(chain, user_agent),
            self.swapper(),
            Arc::new(stream_producer),
            self.transactions_repository(),
            self.subscription_lookup(),
            StoreTransactionsConsumerConfig::read(&self.config()).await?,
        ))
    }

    pub async fn store_transactions_consumer(&self, stream_producer: StreamProducer, metrics: Arc<dyn TransactionStoreMetrics>) -> Result<StoreTransactionsConsumer, Box<dyn Error + Send + Sync>> {
        let cacher = self.cacher().await?;
        Ok(StoreTransactionsConsumer {
            repository: self.transactions_repository(),
            cacher: cacher.clone(),
            assets: self.assets(),
            stream_producer: Arc::new(stream_producer),
            pusher: Pusher::new(self.notifications_repository()),
            config: StoreTransactionsConsumerConfig::read(&self.config()).await?,
            vault_client: SwapVaultAddressClient::new(cacher),
            subscription_lookup: self.subscription_lookup(),
            metrics,
        })
    }

    pub async fn wallet_stream_consumer(&self) -> Result<WalletStreamConsumer, Box<dyn Error + Send + Sync>> {
        Ok(WalletStreamConsumer {
            repository: self.transactions_repository(),
            device_stream: self.cacher().await?,
            retention: self.config().get_duration(ConfigKey::DeviceStreamRetention).await?,
        })
    }

    pub async fn store_pending_transactions_consumer(&self) -> Result<StorePendingTransactionsConsumer, Box<dyn Error + Send + Sync>> {
        Ok(StorePendingTransactionsConsumer::new(self.cacher().await?))
    }

    pub fn store_transactions_swaps_consumer(&self) -> StoreTransactionsSwapsConsumer {
        StoreTransactionsSwapsConsumer::new(self.transactions_repository(), self.config())
    }

    pub fn store_transactions_perpetuals_consumer(&self) -> StoreTransactionsPerpetualsConsumer {
        StoreTransactionsPerpetualsConsumer::new(self.transactions_repository())
    }

    pub async fn transaction_jobs(&self, stream_producer: StreamProducer, metrics: Arc<dyn TransactionQueueMetrics>) -> Result<TransactionJobs, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        let repository = self.transactions_repository();
        let cacher = self.cacher().await?;
        let stream_producer: Arc<dyn StreamProducerQueue> = Arc::new(stream_producer);
        let pending_config = PendingTransactionsUpdaterConfig::from_config(&config).await?;
        let providers = Arc::new(self.chain_providers(&service_user_agent(Service::Daemon, Some("transactions"))));
        let swapper = self.swapper();
        let in_transit_updater = InTransitUpdater::new(
            repository.clone(),
            config,
            swapper.clone(),
            stream_producer.clone(),
            SwapVaultAddressClient::new(cacher.clone()),
            metrics.clone(),
            CheckSchedule::new(Arc::new(cacher.clone()), TransactionQueue::InTransit),
        );
        let pending_updater = PendingTransactionsUpdater::new(
            providers,
            cacher.clone(),
            stream_producer,
            repository,
            pending_config,
            SwapVaultAddressClient::new(cacher.clone()),
            metrics,
            CheckSchedule::new(Arc::new(cacher.clone()), TransactionQueue::Pending),
        );
        Ok(TransactionJobs {
            in_transit_updater: Arc::new(in_transit_updater),
            pending_updater: Arc::new(pending_updater),
            swapper,
            vault_addresses: cacher,
        })
    }
}
