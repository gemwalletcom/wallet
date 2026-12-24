use std::collections::BTreeSet;
use std::error::Error;
use std::sync::Arc;

use cacher::AddressStatusCacher;
use chain_providers::ChainProviders;
use futures::future::{join_all, try_join_all};
use gem_tracing::error_with_fields;
use primitives::{AccountStatuses, AddressStatus, Chain, ChainAddress, EVMChain};
use streamer::{StreamProducerQueue, WalletStreamEvent, WalletStreamPayload};

use crate::subscriptions::SubscriptionLookup;

const ACCOUNT_CONTROL_CHAINS: [Chain; 7] = [Chain::Tron, Chain::Solana, Chain::Xrp, Chain::Stellar, Chain::Algorand, Chain::Aptos, Chain::Near];

pub(crate) struct AddressStatusClient {
    providers: ChainProviders,
    cacher: Arc<dyn AddressStatusCacher>,
    subscription_lookup: Arc<SubscriptionLookup>,
    stream_producer: Arc<dyn StreamProducerQueue>,
}

struct StatusCheck {
    address: ChainAddress,
    statuses: Vec<AddressStatus>,
    is_changed: bool,
}

impl AddressStatusClient {
    pub(crate) fn new(providers: ChainProviders, cacher: Arc<dyn AddressStatusCacher>, subscription_lookup: Arc<SubscriptionLookup>, stream_producer: Arc<dyn StreamProducerQueue>) -> Self {
        Self {
            providers,
            cacher,
            subscription_lookup,
            stream_producer,
        }
    }

    pub(crate) async fn get_statuses(&self, addresses: Vec<ChainAddress>) -> Vec<AccountStatuses> {
        let addresses = addresses.into_iter().filter(|address| has_address_status(address.chain));
        let checks = join_all(addresses.map(|address| self.check(address))).await.into_iter().flatten().collect::<Vec<_>>();
        if let Err(error) = self.publish_changes(&checks).await {
            error_with_fields!("address status event failed", &*error);
        }
        checks
            .into_iter()
            .map(|check| AccountStatuses {
                chain: check.address.chain,
                address: check.address.address,
                statuses: check.statuses,
            })
            .collect()
    }

    async fn check(&self, address: ChainAddress) -> Option<StatusCheck> {
        if let Some(statuses) = self.cacher.address_statuses(&address).await.ok().flatten() {
            return Some(StatusCheck { address, statuses, is_changed: false });
        }

        let statuses = self.providers.get_address_status(address.chain, address.address.clone()).await.ok()?;
        let is_changed = match self.save(&address, &statuses).await {
            Ok(is_changed) => is_changed,
            Err(error) => {
                error_with_fields!("address status save failed", &*error, chain = address.chain.as_ref());
                false
            }
        };
        Some(StatusCheck { address, statuses, is_changed })
    }

    async fn save(&self, address: &ChainAddress, statuses: &[AddressStatus]) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.cacher.set_address_statuses(address, statuses).await?;
        Ok(self.cacher.last_address_statuses(address).await? != statuses)
    }

    async fn publish_changes(&self, checks: &[StatusCheck]) -> Result<(), Box<dyn Error + Send + Sync>> {
        let changes = checks.iter().filter(|check| check.is_changed).collect::<Vec<_>>();
        let subscriptions = try_join_all(changes.iter().map(|check| self.subscription_lookup.get(check.address.chain, vec![check.address.address.clone()]))).await?;
        let wallet_ids = subscriptions.into_iter().flatten().map(|subscription| subscription.wallet_row_id).collect::<BTreeSet<_>>();
        let events = wallet_ids
            .into_iter()
            .map(|wallet_id| WalletStreamPayload {
                wallet_id,
                event: WalletStreamEvent::WalletConfiguration,
            })
            .collect();
        self.stream_producer.publish_wallet_stream_events(events).await?;
        try_join_all(changes.iter().map(|check| self.cacher.set_last_address_statuses(&check.address, &check.statuses))).await?;
        Ok(())
    }
}

fn has_address_status(chain: Chain) -> bool {
    ACCOUNT_CONTROL_CHAINS.contains(&chain) || EVMChain::from_chain(chain).is_some()
}

#[cfg(test)]
mod tests {
    use primitives::DeviceSubscription;
    use serde_json::json;
    use streamer::QueueName;

    use super::*;
    use crate::testkit::{MemoryAddressStatusCacher, MemorySubscriptionRepository, RecordingStreamProducer, StaticChainProvider};

    #[tokio::test]
    async fn test_get_statuses_tells_every_wallet_when_a_status_changes() {
        for (chain, status) in [(Chain::Ethereum, AddressStatus::SmartAccount7702), (Chain::Tron, AddressStatus::ExternallyControlled)] {
            let cacher = Arc::new(MemoryAddressStatusCacher::default());
            let repository = Arc::new(MemorySubscriptionRepository::default());
            let wallet = |wallet_row_id| DeviceSubscription {
                wallet_row_id,
                chain,
                ..DeviceSubscription::mock("address")
            };
            repository.set_subscriptions(vec![wallet(1), wallet(1), wallet(2)]);

            for (statuses, wallet_ids, rule) in [
                (vec![], vec![], "an account with no status is what every wallet expects"),
                (vec![status], vec![1, 2], "a new status reaches each wallet once"),
                (vec![status], vec![], "the same status is not sent again"),
                (vec![], vec![1, 2], "losing the status is a change too"),
            ] {
                let producer = Arc::new(RecordingStreamProducer::new());
                let provider = StaticChainProvider {
                    chain,
                    statuses: statuses.clone(),
                    ..StaticChainProvider::mock()
                };
                let client = AddressStatusClient::new(ChainProviders::mock(provider), cacher.clone(), Arc::new(SubscriptionLookup::new(repository.clone())), producer.clone());
                let get_statuses = || client.get_statuses(vec![ChainAddress::new(chain, "address".to_string()), ChainAddress::new(Chain::Bitcoin, "address".to_string())]);

                cacher.expire();
                assert_eq!(get_statuses().await, vec![AccountStatuses::mock(chain, statuses.clone())], "{rule}");
                assert_eq!(get_statuses().await, vec![AccountStatuses::mock(chain, statuses)], "{rule}");

                let events = wallet_ids.iter().map(|wallet_id| json!({"wallet_id": wallet_id, "event": "walletConfiguration"})).collect::<Vec<_>>();
                assert_eq!(producer.events(QueueName::WalletStreamEvents), events, "{rule}");
            }
        }
    }

    #[tokio::test]
    async fn test_get_statuses_sends_the_event_at_the_next_check_when_it_failed() {
        let cacher = Arc::new(MemoryAddressStatusCacher::default());
        let repository = Arc::new(MemorySubscriptionRepository::default());
        repository.set_subscriptions(vec![DeviceSubscription::mock("address")]);
        let producer = Arc::new(RecordingStreamProducer::new());
        let expected = vec![AccountStatuses::mock(Chain::Ethereum, vec![AddressStatus::SmartAccount7702])];

        for stream_producer in [Arc::new(RecordingStreamProducer::failing("queue unavailable")), producer.clone()] {
            let provider = StaticChainProvider {
                statuses: vec![AddressStatus::SmartAccount7702],
                ..StaticChainProvider::mock()
            };
            let client = AddressStatusClient::new(ChainProviders::mock(provider), cacher.clone(), Arc::new(SubscriptionLookup::new(repository.clone())), stream_producer);

            cacher.expire();
            assert_eq!(client.get_statuses(vec![ChainAddress::new(Chain::Ethereum, "address".to_string())]).await, expected);
        }

        assert_eq!(producer.events(QueueName::WalletStreamEvents), vec![json!({"wallet_id": 1, "event": "walletConfiguration"})]);
    }
}
