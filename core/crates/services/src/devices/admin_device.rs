use serde::{Deserialize, Serialize};

use primitives::{Chain, Device, RewardRedemption, Rewards, WalletId, WalletSource};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminDevice {
    pub device: Device,
    pub price_alert_count: i64,
    pub wallets: Vec<AdminWalletOverview>,
    pub rewards: Vec<AdminWalletRewards>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminWalletOverview {
    pub id: WalletId,
    pub source: WalletSource,
    pub subscription_count: usize,
    pub transaction_count: i64,
    pub fiat_transaction_count: i64,
    pub nft_count: i64,
    pub chains: Vec<Chain>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminWalletRewards {
    pub wallet_id: WalletId,
    pub rewards: Rewards,
    pub redemptions: Vec<RewardRedemption>,
}
