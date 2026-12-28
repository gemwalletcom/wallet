use strum::{Display, EnumIter, IntoEnumIterator};

#[derive(Debug, Clone, PartialEq, EnumIter, Display)]
#[strum(serialize_all = "snake_case")]
pub enum QueueName {
    StoreTransactions,
    NotificationsPriceAlerts,
    NotificationsTransactions,
    NotificationsObservers,
    NotificationsSupport,
    NotificationsRewards,
    NotificationsFailed,
    FetchAssets,
    FetchAssetStatus,
    FetchAssetAssociations,
    FetchPrices,
    FetchPricesMetadata,
    FetchLists,
    FetchBlocks,
    FetchNFTCollectionAssets,
    FetchTokenAssociations,
    FetchCoinAssociations,
    FetchBalanceChanges,
    FetchNftAssociations,
    FetchAddressTransactions,
    FetchTransactions,
    FiatOrderWebhooks,
    SupportWebhooks,
    StorePendingTransactions,
    StoreTransactionsSwaps,
    StoreTransactionsPerpetuals,
    StorePrices,
    RewardsEvents,
    RewardsRedemptions,
    NotificationsFiatPurchase,
    NotificationsInApp,
    WalletStreamEvents,
}

impl QueueName {
    pub fn all() -> Vec<QueueName> {
        QueueName::iter().collect()
    }

    pub fn chain_queues() -> Vec<QueueName> {
        vec![
            QueueName::StoreTransactions,
            QueueName::FetchBlocks,
            QueueName::FetchTokenAssociations,
            QueueName::FetchCoinAssociations,
            QueueName::FetchBalanceChanges,
            QueueName::FetchNftAssociations,
            QueueName::FetchAddressTransactions,
            QueueName::FetchTransactions,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::QueueName;

    #[test]
    fn test_fetch_transactions_queue() {
        assert_eq!(QueueName::FetchTransactions.to_string(), "fetch_transactions");
        assert_eq!(QueueName::chain_queues().into_iter().find(|queue| queue == &QueueName::FetchTransactions), Some(QueueName::FetchTransactions));
    }
}
