use std::error::Error;
use std::time::Duration;

use config_keys::ConfigKey;
use number_formatter::BigNumberFormatter;
use primitives::{Asset, Price, Transaction, TransactionState, TransactionType};
use swapper::cross_chain::{self, SendAddressMap};

use crate::config::ConfigCacher;

pub struct StoreTransactionsConsumerConfig {
    pub swap_outdated_timeout: Duration,
    pub cross_chain_swap_outdated_timeout: Duration,
    pub outdated_block_count: u64,
    pub outdated_min_timeout: Duration,
    pub max_asset_transfer_count: usize,
    pub min_amount_usd: f64,
    pub primary_price_max_age: Duration,
    pub batch_size: usize,
    pub notifications_batch_size: usize,
}

impl StoreTransactionsConsumerConfig {
    pub async fn read(config: &ConfigCacher) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let (swap_outdated_timeout, cross_chain_swap_outdated_timeout, outdated_block_count, outdated_min_timeout, max_asset_transfer_count, min_amount_usd, primary_price_max_age, batch_size, notifications_batch_size) = tokio::try_join!(
            config.get_duration(ConfigKey::TransactionSwapOutdatedTimeout),
            config.get_duration(ConfigKey::TransactionCrossChainSwapOutdatedTimeout),
            config.get_i64(ConfigKey::TransactionsOutdatedBlockCount),
            config.get_duration(ConfigKey::TransactionsOutdatedMinTimeout),
            config.get_usize(ConfigKey::TransactionsMaxAssetTransferCount),
            config.get_f64(ConfigKey::TransactionsMinAmountUsd),
            config.get_duration(ConfigKey::PricePrimaryMaxAge),
            config.get_usize(ConfigKey::TransactionsStoreBatchSize),
            config.get_usize(ConfigKey::TransactionsNotificationsBatchSize),
        )?;
        Ok(Self {
            swap_outdated_timeout,
            cross_chain_swap_outdated_timeout,
            outdated_block_count: outdated_block_count as u64,
            outdated_min_timeout,
            max_asset_transfer_count,
            min_amount_usd,
            primary_price_max_age,
            batch_size: batch_size.max(1),
            notifications_batch_size: notifications_batch_size.max(1),
        })
    }

    pub fn is_transaction_outdated(&self, transaction: &Transaction) -> bool {
        transaction.created_at.elapsed() > self.outdated_timeout(transaction)
    }

    fn outdated_timeout(&self, transaction: &Transaction) -> Duration {
        if transaction.transaction_type == TransactionType::Swap {
            return match transaction.swap_metadata() {
                Some(metadata) if metadata.from.asset_id.chain != metadata.to.asset_id.chain => self.cross_chain_swap_outdated_timeout,
                _ => self.swap_outdated_timeout,
            };
        }
        let block_time_secs = transaction.asset_id.chain.block_time() as u64 / 1000;
        Duration::from_secs(block_time_secs * self.outdated_block_count).max(self.outdated_min_timeout)
    }

    pub fn should_notify_transaction(&self, transaction: &Transaction, address: &str, is_notify_devices: bool, send_addresses: &SendAddressMap) -> bool {
        is_notify_devices
            && transaction.state != TransactionState::InTransit
            && (!transaction.state.is_failed() || transaction.is_sent(address.to_string()))
            && !cross_chain::is_received_from_vault(transaction, address, send_addresses)
            && !self.is_transaction_outdated(transaction)
    }

    pub fn is_transaction_insufficient_amount(&self, transaction: &Transaction, asset: &Asset, price: Option<Price>, min_amount: f64) -> bool {
        if transaction.transaction_type == TransactionType::Transfer
            && let Ok(amount) = BigNumberFormatter::value_as_f64(&transaction.value, asset.decimals)
            && let Some(price) = price
        {
            return amount * price.price <= min_amount;
        }
        false
    }

    pub fn should_store_transaction(&self, transaction: &Transaction, subscription_addresses: &[String]) -> bool {
        subscription_addresses.contains(&transaction.from) || self.is_transaction_within_asset_transfer_limit(transaction)
    }

    pub fn is_transaction_within_asset_transfer_limit(&self, transaction: &Transaction) -> bool {
        transaction.asset_transfers_metadata().is_none_or(|metadata| metadata.asset_transfers.len() <= self.max_asset_transfer_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_bigint::BigUint;
    use primitives::{AssetId, Chain, DateTime, SwapProvider, TransactionAssetValue, TransactionSwapMetadata, TransactionType, transaction_metadata_types::TransactionAssetTransfer};

    #[test]
    fn test_is_transaction_outdated() {
        let config = StoreTransactionsConsumerConfig::mock();
        let transfer = Transaction::mock_utxo(vec![], vec![]);
        let same_chain_swap = Transaction {
            metadata: serde_json::to_value(TransactionSwapMetadata {
                to: TransactionAssetValue::mock(AssetId::from_chain(Chain::Ethereum)),
                ..TransactionSwapMetadata::mock()
            })
            .ok(),
            ..Transaction::mock_swap()
        };
        let cross_chain_swap = Transaction::mock_swap();

        for (transaction, timeout) in [
            (transfer.clone(), config.outdated_timeout(&transfer)),
            (same_chain_swap, config.swap_outdated_timeout),
            (cross_chain_swap, config.cross_chain_swap_outdated_timeout),
        ] {
            let second = Duration::from_secs(1);

            assert!(config.is_transaction_outdated(&Transaction {
                created_at: DateTime::now() - timeout - second,
                ..transaction.clone()
            }));
            assert!(!config.is_transaction_outdated(&Transaction {
                created_at: DateTime::now() - timeout + second,
                ..transaction
            }));
        }
    }

    #[test]
    fn test_is_transaction_insufficient_amount() {
        use primitives::AssetId;
        use primitives::DateTime;

        let config = StoreTransactionsConsumerConfig::mock();

        let token_asset = Asset::mock_erc20();
        let native_asset = Asset::mock_btc();

        let price_high = Some(Price::new(1.0, 0.0, DateTime::now(), primitives::PriceProvider::Coingecko));
        let price_low = Some(Price::new(0.005, 0.0, DateTime::now(), primitives::PriceProvider::Coingecko));

        let transaction_transfer = Transaction::mock_with_params(
            AssetId::from(Chain::Ethereum, Some("0xA0b86a33E6441066d64bb38954e41F6b4b925c59".to_string())),
            TransactionType::Transfer,
            BigUint::from(100_000u64),
        );

        let transaction_swap = Transaction::mock_with_params(AssetId::from(Chain::Ethereum, Some("0xA0b86a33E6441066d64bb38954e41F6b4b925c59".to_string())), TransactionType::Swap, BigUint::from(100_000u64));

        let test_cases = vec![
            (transaction_transfer.clone(), &token_asset, price_high, 0.01, false),
            (transaction_transfer.clone(), &token_asset, price_low, 0.01, true),
            (transaction_transfer.clone(), &token_asset, price_high, 0.5, true),
            (transaction_transfer.clone(), &native_asset, price_low, 0.01, true),
            (transaction_transfer, &token_asset, None, 0.01, false),
            (transaction_swap, &token_asset, price_low, 0.01, false),
        ];

        for (transaction, asset, price, min_amount, expected) in test_cases {
            assert_eq!(config.is_transaction_insufficient_amount(&transaction, asset, price, min_amount), expected);
        }
    }

    #[test]
    fn test_is_transaction_within_asset_transfer_limit() {
        let config = StoreTransactionsConsumerConfig::mock();
        let transfer = TransactionAssetTransfer {
            asset: TransactionAssetValue::new(AssetId::from_token(Chain::Ethereum, "0xtoken"), BigUint::from(1u8)),
            from: "0xfrom".to_string(),
            to: "0xto".to_string(),
        };

        assert!(config.is_transaction_within_asset_transfer_limit(&Transaction::mock_with_asset_transfers(vec![transfer.clone(); 10])));
        assert!(!config.is_transaction_within_asset_transfer_limit(&Transaction::mock_with_asset_transfers(vec![transfer; 11])));
        assert!(config.is_transaction_within_asset_transfer_limit(&Transaction::mock()));
    }

    #[test]
    fn test_should_notify_transaction() {
        let config = StoreTransactionsConsumerConfig::mock();
        let empty = SendAddressMap::new();

        assert!(config.should_notify_transaction(&Transaction::mock(), "0xfrom", true, &empty));

        let failed = Transaction {
            state: TransactionState::Reverted,
            ..Transaction::mock()
        };
        assert!(config.should_notify_transaction(&failed, "0xfrom", true, &empty), "the sender hears that its transaction failed");
        assert!(!config.should_notify_transaction(&failed, "0xto", true, &empty), "a failed incoming transaction delivered nothing");
    }

    #[test]
    fn test_should_notify_transaction_in_transit() {
        let config = StoreTransactionsConsumerConfig::mock();
        let empty = SendAddressMap::new();
        let transaction = Transaction {
            state: TransactionState::InTransit,
            ..Transaction::mock()
        };
        assert!(!config.should_notify_transaction(&transaction, "0xfrom", true, &empty));
    }

    #[test]
    fn test_should_notify_transaction_no_devices() {
        let config = StoreTransactionsConsumerConfig::mock();
        let empty = SendAddressMap::new();
        assert!(!config.should_notify_transaction(&Transaction::mock(), "0xfrom", false, &empty));
    }

    #[test]
    fn test_should_notify_transaction_from_vault() {
        let config = StoreTransactionsConsumerConfig::mock();
        let transaction = Transaction::mock();
        let vault_addresses = SendAddressMap::from([(transaction.from.clone(), SwapProvider::Thorchain)]);
        assert!(!config.should_notify_transaction(&transaction, "0xto", true, &vault_addresses));

        let payout = Transaction::mock_with_asset_transfers(vec![TransactionAssetTransfer {
            asset: TransactionAssetValue::new(AssetId::from_chain(Chain::Ethereum), BigUint::from(1u8)),
            from: "0xvault".to_string(),
            to: "0xuser".to_string(),
        }]);
        let payout_addresses = SendAddressMap::from([("0xvault".to_string(), SwapProvider::Mayan)]);
        assert!(!config.should_notify_transaction(&payout, "0xuser", true, &payout_addresses));
    }
}
