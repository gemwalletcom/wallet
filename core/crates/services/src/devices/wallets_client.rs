use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::sync::Arc;

use gem_address::{is_derived_address, parse_address, validate_address};
use primitives::{AddressChains, Chain, RequestError, WalletId, WalletSource, WalletSubscription, WalletSubscriptionChains, WalletType};
use storage::WalletRecord;
use streamer::{ChainAddressPayload, StreamProducerQueue};

use super::admin_device::AdminWalletOverview;
use super::repository::Repository;

#[derive(Clone)]
pub struct WalletsClient {
    repository: Arc<dyn Repository>,
    stream_producer: Arc<dyn StreamProducerQueue>,
    subscriptions_limit: usize,
}

impl WalletsClient {
    pub(crate) fn new(repository: Arc<dyn Repository>, stream_producer: Arc<dyn StreamProducerQueue>, subscriptions_limit: usize) -> Self {
        Self {
            repository,
            stream_producer,
            subscriptions_limit,
        }
    }

    pub async fn get_subscriptions(&self, device_row_id: i32) -> Result<Vec<WalletSubscriptionChains>, Box<dyn Error + Send + Sync>> {
        let rows = self.repository.get_subscriptions(device_row_id).await?;

        Ok(rows
            .into_iter()
            .fold(BTreeMap::<String, (WalletId, Vec<Chain>)>::new(), |mut acc, (wallet, subscription)| {
                acc.entry(wallet.wallet_id.id()).or_insert((wallet.wallet_id, Vec::new())).1.push(subscription.chain);
                acc
            })
            .into_values()
            .map(|(wallet_id, mut chains)| {
                chains.sort_by(|a, b| a.as_ref().cmp(b.as_ref()));
                WalletSubscriptionChains { wallet_id, chains }
            })
            .collect())
    }

    pub async fn get_wallet_subscriptions(&self, device_id: &str) -> Result<Vec<WalletSubscription>, Box<dyn Error + Send + Sync>> {
        let rows = self.repository.get_device_subscriptions(device_id.to_string()).await?;
        let mut subscriptions = BTreeMap::<String, (WalletId, WalletSource, BTreeMap<String, BTreeSet<Chain>>)>::new();

        for (wallet, subscription) in rows {
            subscriptions
                .entry(wallet.wallet_id.id())
                .or_insert_with(|| (wallet.wallet_id, wallet.source, BTreeMap::new()))
                .2
                .entry(subscription.address)
                .or_default()
                .insert(subscription.chain);
        }

        Ok(subscriptions.into_values().map(|(wallet_id, source, addresses)| wallet_subscription(wallet_id, source, addresses)).collect())
    }

    pub async fn get_wallet_overviews(&self, device_row_id: i32) -> Result<Vec<(WalletRecord, AdminWalletOverview)>, Box<dyn Error + Send + Sync>> {
        Ok(self.repository.get_wallet_overviews(device_row_id).await?)
    }

    pub async fn get_wallet_subscription(&self, device_id: &str, wallet_id: &str) -> Result<WalletSubscription, Box<dyn Error + Send + Sync>> {
        let (wallet, rows) = self.repository.get_device_wallet_subscriptions(device_id.to_string(), wallet_id.to_string()).await?;
        let mut addresses = BTreeMap::<String, BTreeSet<Chain>>::new();

        for subscription in rows {
            addresses.entry(subscription.address).or_default().insert(subscription.chain);
        }

        Ok(wallet_subscription(wallet.wallet_id, wallet.source, addresses))
    }

    pub async fn add_subscriptions(&self, device_row_id: i32, wallet_subscriptions: Vec<WalletSubscription>) -> Result<usize, Box<dyn Error + Send + Sync>> {
        if wallet_subscriptions.is_empty() {
            return Ok(0);
        }
        let count: usize = wallet_subscriptions.iter().map(|x| x.chain_addresses().len()).sum();
        if count > self.subscriptions_limit {
            return Err(RequestError::LimitReached.into());
        }
        let wallet_subscriptions = valid_subscriptions(wallet_subscriptions)?;

        let payload: Vec<ChainAddressPayload> = wallet_subscriptions
            .iter()
            .filter(|x| x.source == Some(WalletSource::Import))
            .flat_map(WalletSubscription::chain_addresses)
            .filter(|x| !x.chain.is_deprecated())
            .map(ChainAddressPayload::from)
            .collect();
        let count = self.repository.add_subscriptions(device_row_id, wallet_subscriptions).await?;

        if !payload.is_empty() {
            self.stream_producer.publish_new_addresses(payload).await?;
        }

        Ok(count)
    }

    pub async fn delete_subscriptions(&self, device_row_id: i32, subscriptions: Vec<WalletSubscriptionChains>) -> Result<usize, Box<dyn Error + Send + Sync>> {
        if subscriptions.is_empty() {
            return Ok(0);
        }

        Ok(self.repository.delete_subscriptions(device_row_id, subscriptions).await?)
    }
}

fn wallet_subscription(wallet_id: WalletId, source: WalletSource, addresses: BTreeMap<String, BTreeSet<Chain>>) -> WalletSubscription {
    WalletSubscription {
        wallet_id,
        source: Some(source),
        subscriptions: addresses.into_iter().map(|(address, chains)| AddressChains::new(address, chains.into_iter().collect())).collect(),
    }
}

fn valid_subscriptions(wallet_subscriptions: Vec<WalletSubscription>) -> Result<Vec<WalletSubscription>, RequestError> {
    let (view, derived): (Vec<_>, Vec<_>) = wallet_subscriptions.into_iter().partition(|x| x.wallet_id.wallet_type() == WalletType::View);
    if !derived.iter().all(is_derived_wallet) {
        return Err(RequestError::Invalid);
    }
    let view = view
        .into_iter()
        .filter(|x| validate_address(x.wallet_id.address(), address_chain(&x.wallet_id)))
        .map(view_subscription)
        .filter(|x| !x.subscriptions.is_empty());
    Ok(derived.into_iter().chain(view).collect())
}

fn is_derived_wallet(wallet: &WalletSubscription) -> bool {
    is_derived_address(wallet.wallet_id.address(), address_chain(&wallet.wallet_id)) && wallet.chain_addresses().iter().all(|x| is_derived_address(&x.address, x.chain))
}

fn address_chain(wallet_id: &WalletId) -> Chain {
    wallet_id.chain().unwrap_or(Chain::Ethereum)
}

fn view_subscription(wallet: WalletSubscription) -> WalletSubscription {
    let subscriptions = wallet
        .chain_addresses()
        .into_iter()
        .filter_map(|x| parse_address(&x.address, x.chain).map(|address| AddressChains::new(address, vec![x.chain])))
        .collect();
    WalletSubscription { subscriptions, ..wallet }
}

#[cfg(test)]
mod tests {
    use primitives::testkit::signer_mock::TEST_EVM_RECIPIENT;

    use super::*;

    fn view(chain: Chain, address: &str) -> WalletSubscription {
        WalletSubscription {
            wallet_id: WalletId::View(chain, address.to_string()),
            ..WalletSubscription::mock(address, vec![AddressChains::new(address.to_string(), vec![chain])])
        }
    }

    #[test]
    fn test_valid_subscriptions() {
        let phrase = |wallet_id, chains| WalletSubscription::mock(wallet_id, vec![AddressChains::new(TEST_EVM_RECIPIENT.to_string(), chains)]);
        let wallet = phrase(TEST_EVM_RECIPIENT, vec![Chain::Ethereum, Chain::SmartChain]);
        let single = WalletSubscription {
            wallet_id: WalletId::Single(Chain::BitcoinCash, "bitcoincash:qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6a".to_string()),
            ..WalletSubscription::mock("", vec![AddressChains::new("qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6a".to_string(), vec![Chain::BitcoinCash])])
        };
        let junk_view = WalletSubscription {
            wallet_id: WalletId::View(Chain::Ethereum, "junk".to_string()),
            ..view(Chain::Ethereum, TEST_EVM_RECIPIENT)
        };

        assert_eq!(valid_subscriptions(vec![view(Chain::Sui, TEST_EVM_RECIPIENT), junk_view, wallet.clone(), single.clone()]), Ok(vec![wallet, single]));
        assert_eq!(valid_subscriptions(vec![phrase(TEST_EVM_RECIPIENT, vec![Chain::Ethereum, Chain::Solana])]), Err(RequestError::Invalid));
        for wallet_id in ["test001", &TEST_EVM_RECIPIENT.to_lowercase()] {
            assert_eq!(valid_subscriptions(vec![phrase(wallet_id, vec![Chain::Ethereum])]), Err(RequestError::Invalid), "{wallet_id}");
        }
    }

    #[test]
    fn test_view_subscription() {
        let chain_addresses = |chain, address: &str| view_subscription(view(chain, address)).subscriptions;

        assert_eq!(
            chain_addresses(Chain::Ethereum, &TEST_EVM_RECIPIENT.to_lowercase()),
            vec![AddressChains::new(TEST_EVM_RECIPIENT.to_string(), vec![Chain::Ethereum])]
        );
        assert_eq!(chain_addresses(Chain::Sui, TEST_EVM_RECIPIENT), vec![]);
    }
}
