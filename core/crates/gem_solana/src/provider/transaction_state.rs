use async_trait::async_trait;
use chain_traits::ChainTransactionState;
use std::error::Error;

use gem_client::Client;
use primitives::{TransactionChange, TransactionState, TransactionStateRequest, TransactionUpdate};

use super::failure_reason_mapper::map_failure_reason;

use crate::models::BlockTransaction;
use crate::rpc::SolanaProvider;

#[async_trait]
impl<C: Client + Clone> ChainTransactionState for SolanaProvider<C> {
    async fn get_transaction_status(&self, request: TransactionStateRequest) -> Result<TransactionUpdate, Box<dyn Error + Sync + Send>> {
        let transaction: Option<BlockTransaction> = self.get_transaction(&request.id).await?;

        Ok(map_transaction_update(transaction.as_ref()))
    }
}

fn map_transaction_update(transaction: Option<&BlockTransaction>) -> TransactionUpdate {
    let Some(transaction) = transaction else {
        return TransactionUpdate::new_state(TransactionState::Pending);
    };
    if !transaction.meta.has_error() {
        return TransactionUpdate::new_state(TransactionState::Confirmed);
    }
    TransactionUpdate::new(TransactionState::Reverted, map_failure_reason(transaction).map(TransactionChange::failed).into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{JsonRpcResult, TransactionFailureReason};

    #[test]
    fn test_map_transaction_update_confirmed() {
        let confirmed = serde_json::from_str::<JsonRpcResult<Option<BlockTransaction>>>(include_str!("../../testdata/transaction_state_transfer_sol.json"))
            .unwrap()
            .result;

        assert_eq!(map_transaction_update(confirmed.as_ref()), TransactionUpdate::new_state(TransactionState::Confirmed));
    }

    #[test]
    fn test_map_transaction_update_reverted() {
        let reverted = serde_json::from_str::<JsonRpcResult<Option<BlockTransaction>>>(include_str!("../../testdata/transaction_state_reverted_program_error.json"))
            .unwrap()
            .result;

        assert_eq!(map_transaction_update(reverted.as_ref()), TransactionUpdate::new_state(TransactionState::Reverted));

        let insufficient_fee = serde_json::from_str::<JsonRpcResult<Option<BlockTransaction>>>(include_str!("../../testdata/transaction_state_reverted_insufficient_lamports.json"))
            .unwrap()
            .result;
        assert_eq!(
            map_transaction_update(insufficient_fee.as_ref()),
            TransactionUpdate::new(TransactionState::Reverted, vec![TransactionChange::failed(TransactionFailureReason::InsufficientFee)])
        );
    }

    #[test]
    fn test_map_transaction_update_pending_when_transaction_not_found() {
        let pending = serde_json::from_str::<JsonRpcResult<Option<BlockTransaction>>>(include_str!("../../testdata/transaction_state_pending_not_found.json"))
            .unwrap()
            .result;

        assert_eq!(map_transaction_update(pending.as_ref()), TransactionUpdate::new_state(TransactionState::Pending));
    }
}
