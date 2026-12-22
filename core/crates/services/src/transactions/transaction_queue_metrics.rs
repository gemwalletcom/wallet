use std::collections::BTreeMap;
use std::time::Duration;

use primitives::{Chain, SwapProvider, Transaction, TransactionType};
use strum::{AsRefStr, IntoStaticStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, AsRefStr, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum TransactionQueue {
    Pending,
    InTransit,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TransactionQueueGroup {
    pub chain: Chain,
    pub transaction_type: Option<TransactionType>,
    pub to_chain: Option<Chain>,
    pub provider: Option<SwapProvider>,
}

impl TransactionQueueGroup {
    pub fn new(chain: Chain) -> Self {
        Self {
            chain,
            transaction_type: None,
            to_chain: None,
            provider: None,
        }
    }

    pub fn transaction(transaction: &Transaction) -> Self {
        let swap = transaction.swap_metadata();
        Self {
            chain: transaction.id.chain,
            transaction_type: Some(transaction.transaction_type.clone()),
            to_chain: swap.as_ref().map(|metadata| metadata.to_asset.chain),
            provider: swap.and_then(|metadata| metadata.swap_provider()),
        }
    }

    pub fn swap(chain: Chain, to_chain: Option<Chain>, provider: Option<SwapProvider>) -> Self {
        Self {
            chain,
            transaction_type: Some(TransactionType::Swap),
            to_chain,
            provider,
        }
    }
}

pub trait TransactionQueueMetrics: Send + Sync {
    fn record_queue(&self, queue: TransactionQueue, counts: BTreeMap<TransactionQueueGroup, usize>);
    fn record_completion(&self, queue: TransactionQueue, group: TransactionQueueGroup, elapsed: Duration);
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_bigint::BigUint;
    use primitives::{AssetId, TransactionSwapMetadata};

    #[test]
    fn test_transaction_group() {
        let metadata = TransactionSwapMetadata::new(AssetId::from_chain(Chain::Ethereum), BigUint::from(1u32), AssetId::from_chain(Chain::Bitcoin), BigUint::from(1u32), SwapProvider::Thorchain);
        let swap = Transaction {
            metadata: serde_json::to_value(metadata).ok(),
            ..Transaction::mock_swap()
        };
        let transfer = Transaction::mock();

        assert_eq!(TransactionQueueGroup::transaction(&swap), TransactionQueueGroup::swap(Chain::Ethereum, Some(Chain::Bitcoin), Some(SwapProvider::Thorchain)));
        assert_eq!(
            TransactionQueueGroup::transaction(&transfer),
            TransactionQueueGroup {
                transaction_type: Some(TransactionType::Transfer),
                ..TransactionQueueGroup::new(transfer.id.chain)
            }
        );
    }
}
