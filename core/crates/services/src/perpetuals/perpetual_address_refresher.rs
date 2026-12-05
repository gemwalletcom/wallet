use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use chain_providers::ChainProviders;
use gem_tracing::info_with_fields;
use primitives::PerpetualProvider;
use primitives::perpetual::PerpetualAddress;

use super::repository::Repository;
use crate::subscriptions::SubscriptionLookup;

pub struct PerpetualAddressRefresher {
    providers: Arc<ChainProviders>,
    repository: Arc<dyn Repository>,
    subscription_lookup: Arc<SubscriptionLookup>,
    addresses: CacherClient,
}

impl PerpetualAddressRefresher {
    pub(crate) fn new(providers: Arc<ChainProviders>, repository: Arc<dyn Repository>, subscription_lookup: Arc<SubscriptionLookup>, addresses: CacherClient) -> Self {
        Self {
            providers,
            repository,
            subscription_lookup,
            addresses,
        }
    }

    pub async fn update(&self, provider: PerpetualProvider) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let chain = provider.chain();
        let stored = self.repository.get_perpetual_addresses(provider).await?;
        let referrals = self.providers.get_perpetual_addresses(chain).await?;
        let is_seeding = self.addresses.active_addresses(chain).await?.is_empty();

        let traded = traded_addresses(&stored, &referrals, is_seeding);
        let changed = changed_addresses(&stored, referrals);
        let count = self.repository.set_perpetual_addresses(changed).await?;

        let subscribed = self.subscription_lookup.get(chain, traded).await?.into_iter().map(|subscription| subscription.address).collect::<HashSet<_>>();
        let activated = subscribed.into_iter().collect::<Vec<_>>();
        self.addresses.add_active_addresses(chain, &activated).await?;

        info_with_fields!("perpetual_refresher", chain = chain.as_ref(), changed = count, activated = activated.len(), seeding = is_seeding);

        Ok(count)
    }
}

fn traded_addresses(stored: &[PerpetualAddress], referrals: &[PerpetualAddress], is_seeding: bool) -> Vec<String> {
    let volumes = stored.iter().map(|address| (address.address.as_str(), address.cumulative_volume_usd)).collect::<HashMap<_, _>>();
    referrals
        .iter()
        .filter(|referral| {
            let baseline = if is_seeding { 0.0 } else { volumes.get(referral.address.as_str()).copied().unwrap_or(0.0) };
            referral.cumulative_volume_usd > baseline
        })
        .map(|referral| referral.address.clone())
        .collect()
}

fn changed_addresses(stored: &[PerpetualAddress], referrals: Vec<PerpetualAddress>) -> Vec<PerpetualAddress> {
    let stored = stored.iter().map(|address| (address.address.as_str(), address)).collect::<HashMap<_, _>>();
    referrals.into_iter().filter(|referral| stored.get(referral.address.as_str()) != Some(&referral)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_traded_addresses() {
        let stored = vec![PerpetualAddress::mock_with_volume("0x1", 100.0), PerpetualAddress::mock_with_volume("0x2", 50.0)];
        let referrals = vec![
            PerpetualAddress::mock_with_volume("0x1", 150.0),
            PerpetualAddress::mock_with_volume("0x2", 50.0),
            PerpetualAddress::mock_with_volume("0x3", 10.0),
            PerpetualAddress::mock("0x4"),
        ];

        assert_eq!(traded_addresses(&stored, &referrals, false), vec!["0x1", "0x3"]);
        assert_eq!(traded_addresses(&stored, &referrals, true), vec!["0x1", "0x2", "0x3"]);
    }

    #[test]
    fn test_changed_addresses() {
        let stored = vec![PerpetualAddress::mock("0x1"), PerpetualAddress::mock("0x2")];
        let grown = PerpetualAddress::mock_with_volume("0x2", 10.0);
        let referrals = vec![PerpetualAddress::mock("0x1"), grown.clone(), PerpetualAddress::mock("0x3")];

        assert_eq!(changed_addresses(&stored, referrals), vec![grown, PerpetualAddress::mock("0x3")]);
    }
}
