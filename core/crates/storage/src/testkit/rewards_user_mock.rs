use primitives::{Chain, Currency, Device, FiatRate, FiatRateProvider};

use crate::{ChainsRepository, DatabaseClient, DatabaseError, DevicesRepository, FiatRepository, NewWallet, RewardsRepository, WalletsRepository};

pub struct RewardsUser {
    pub device_id: i32,
    pub wallet_id: i32,
    pub username: String,
}

impl RewardsUser {
    pub fn mock(client: &mut DatabaseClient, address: &str) -> Result<Self, DatabaseError> {
        client.add_chains(vec![Chain::Ethereum])?;
        client.set_fiat_rates(FiatRateProvider::Coingecko, vec![FiatRate { symbol: Currency::USD, rate: 1.0 }])?;
        client.add_device(Device {
            id: address.to_string(),
            token: address.to_string(),
            ..Device::mock()
        })?;
        let device_id = client.get_device_record(address)?.id;
        let wallet_id = client.get_or_create_wallet(NewWallet::mock(address))?.id;
        client.add_subscriptions(device_id, vec![(wallet_id, Chain::Ethereum, address.to_string())])?;
        let username = client.get_or_add_reward_identity(wallet_id, device_id)?.username;
        Ok(Self { device_id, wallet_id, username })
    }
}
