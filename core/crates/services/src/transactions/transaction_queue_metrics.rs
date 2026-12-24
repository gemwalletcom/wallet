use std::collections::BTreeMap;
use std::time::Duration;

use primitives::{Chain, SwapProvider, Transaction, TransactionState, TransactionType};
use strum::{AsRefStr, IntoStaticStr};
use swapper::cross_chain::{self, DepositAddressMap};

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

    pub fn transaction(transaction: &Transaction, deposit_addresses: &DepositAddressMap) -> Self {
        Self {
            chain: transaction.id.chain,
            transaction_type: Some(transaction.transaction_type.clone()),
            to_chain: cross_chain::to_chain(transaction),
            provider: cross_chain::in_transit_swap_provider(transaction, deposit_addresses).filter(|_| transaction.transaction_type == TransactionType::Swap),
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
    fn record_completion(&self, queue: TransactionQueue, group: TransactionQueueGroup, state: TransactionState, elapsed: Duration);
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
        let refunded = Transaction { metadata: None, ..Transaction::mock_swap() };
        let transfer = Transaction::mock();
        let deposit_addresses = DepositAddressMap::from([(refunded.id.to_string(), SwapProvider::Thorchain), (transfer.id.to_string(), SwapProvider::Thorchain)]);

        assert_eq!(
            TransactionQueueGroup::transaction(&refunded, &deposit_addresses),
            TransactionQueueGroup::swap(refunded.id.chain, None, Some(SwapProvider::Thorchain))
        );
        assert_eq!(
            TransactionQueueGroup::transaction(&swap, &DepositAddressMap::new()),
            TransactionQueueGroup::swap(Chain::Ethereum, Some(Chain::Bitcoin), Some(SwapProvider::Thorchain))
        );
        assert_eq!(
            TransactionQueueGroup::transaction(&transfer, &deposit_addresses),
            TransactionQueueGroup {
                transaction_type: Some(TransactionType::Transfer),
                ..TransactionQueueGroup::new(transfer.id.chain)
            }
        );
    }
}
