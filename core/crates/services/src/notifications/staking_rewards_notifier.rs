use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use super::repository::Repository;
use cacher::{CacherClient, ThrottledTask};
use chain_providers::ChainProviders;
use gem_tracing::info_with_fields;
use localizer::LanguageLocalizer;
use num_bigint::BigUint;
use number_formatter::{BigNumberFormatter, ValueFormatter, ValueStyle};
use primitives::chain_config::RewardsClaim;
use primitives::{Asset, Chain, DateTime, DelegationBase, DeviceSubscription, TransactionType};
use push_notification::{GorushNotification, PushNotification};
use streamer::{NotificationsPayload, StreamProducerQueue};

use crate::subscriptions::SubscriptionLookup;

#[derive(Clone, Copy)]
pub struct StakeRewardsConfig {
    pub threshold: f64,
    pub lookback: Duration,
    pub address_limit: i64,
    pub device_cooldown: Duration,
}

pub struct StakingRewardsNotifier {
    chain_providers: Arc<ChainProviders>,
    repository: Arc<dyn Repository>,
    config: StakeRewardsConfig,
    throttle: CacherClient,
    stream_producer: Arc<dyn StreamProducerQueue>,
    subscription_lookup: Arc<SubscriptionLookup>,
}

impl StakingRewardsNotifier {
    pub(crate) fn new(
        chain_providers: Arc<ChainProviders>,
        repository: Arc<dyn Repository>,
        config: StakeRewardsConfig,
        throttle: CacherClient,
        stream_producer: Arc<dyn StreamProducerQueue>,
        subscription_lookup: Arc<SubscriptionLookup>,
    ) -> Self {
        Self {
            chain_providers,
            repository,
            config,
            throttle,
            stream_producer,
            subscription_lookup,
        }
    }

    pub fn chains() -> Vec<Chain> {
        Chain::stakeable().into_iter().filter(|chain| chain.stake_config().is_some_and(|config| config.rewards_claim.is_some())).collect()
    }

    pub async fn check_chain(&self, chain: Chain) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let since = DateTime::now() - self.config.lookback;
        let kinds = TransactionType::staking_types();
        let addresses = self.repository.get_addresses_with_transactions(chain, kinds, since, self.config.address_limit).await?;

        let mut notified = 0;
        for address in &addresses {
            match self.notify_address(chain, address).await {
                Ok(true) => notified += 1,
                Ok(false) => {}
                Err(error) => {
                    gem_tracing::error("staking rewards notifier", error.as_ref());
                }
            }
        }

        info_with_fields!("staking rewards notifier", chain = chain.as_ref(), addresses = addresses.len(), notified = notified);
        Ok(notified)
    }

    async fn notify_address(&self, chain: Chain, address: &str) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let subscriptions = self.subscription_lookup.get(chain, vec![address.to_string()]).await?;
        if subscriptions.is_empty() {
            return Ok(false);
        }

        let delegations = self.chain_providers.get_staking_delegations(chain, address.to_string()).await?;

        let total_staked = DelegationBase::total_active_balance(&delegations);
        let total_rewards = match chain.stake_config().and_then(|config| config.rewards_claim) {
            Some(RewardsClaim::Account) => self.chain_providers.get_balance_staking(chain, address.to_string()).await?.map(|balance| balance.balance.rewards).unwrap_or_default(),
            Some(RewardsClaim::Validator | RewardsClaim::AllValidators) | None => DelegationBase::total_active_rewards(&delegations),
        };
        if !Self::reaches_threshold(&total_rewards, &total_staked, self.config.threshold) {
            return Ok(false);
        }

        let asset = Asset::from_chain(chain);
        let rewards_value = ValueFormatter::format(ValueStyle::Auto, total_rewards, asset.decimals)?;

        let alert = ThrottledTask::StakeRewardsAlert { chain: chain.as_ref(), address };
        if !self.throttle.try_start(alert).await? {
            return Ok(false);
        }

        let mut notifications = Vec::new();
        for notification in subscriptions.into_iter().filter_map(|sub| Self::create_notification(sub, &rewards_value, &asset)) {
            let device_alert = ThrottledTask::StakeRewardsDeviceAlert {
                device_id: &notification.device_id,
                cooldown: self.config.device_cooldown,
            };
            if self.throttle.try_start(device_alert).await? {
                notifications.push(notification);
            }
        }
        if notifications.is_empty() {
            self.throttle.reset(&[alert]).await?;
            return Ok(false);
        }

        self.stream_producer.publish_notifications_observers(NotificationsPayload::new(notifications)).await?;

        Ok(true)
    }

    fn reaches_threshold(rewards: &BigUint, staked: &BigUint, threshold: f64) -> bool {
        *rewards > BigUint::ZERO && BigNumberFormatter::ratio(rewards, staked) >= threshold
    }

    fn create_notification(sub: DeviceSubscription, rewards_value: &str, asset: &Asset) -> Option<GorushNotification> {
        let localizer = LanguageLocalizer::new_with_language(sub.device.locale.as_ref());
        let notification = localizer.notification_stake_rewards(rewards_value, &asset.name);
        let data = PushNotification::new_stake(sub.wallet_id, asset.id.clone());
        GorushNotification::from_device(sub.device, notification.title, notification.description, data).map(|push| push.with_chain(asset.chain()))
    }
}

#[cfg(test)]
mod tests {
    use num_bigint::BigUint;

    use super::StakingRewardsNotifier;

    #[test]
    fn test_reaches_threshold() {
        let staked = BigUint::from(1000u32);

        assert!(!StakingRewardsNotifier::reaches_threshold(&BigUint::ZERO, &staked, 0.0));
        assert!(!StakingRewardsNotifier::reaches_threshold(&BigUint::from(9u32), &staked, 0.01));
        assert!(StakingRewardsNotifier::reaches_threshold(&BigUint::from(10u32), &staked, 0.01));
        assert!(!StakingRewardsNotifier::reaches_threshold(&BigUint::from(10u32), &BigUint::ZERO, 0.01));
    }
}
