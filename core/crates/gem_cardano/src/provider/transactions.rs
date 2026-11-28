use async_trait::async_trait;
use chain_traits::{BlockNotAvailable, ChainBlockTransactions, ChainTransaction, ChainTransactions, TransactionIdRequest, TransactionsRequest, TransactionsResult};
use std::error::Error;

use gem_client::Client;
use primitives::Transaction;

use crate::provider::transactions_mapper::{map_transaction, map_transactions_by_address};
use crate::rpc::client::CardanoClient;

#[async_trait]
impl<C: Client> ChainBlockTransactions for CardanoClient<C> {
    async fn get_transactions_by_block(&self, block_number: u64) -> Result<Vec<Transaction>, Box<dyn Error + Send + Sync>> {
        let block = self.get_block(block_number).await?.ok_or(BlockNotAvailable(block_number))?;
        let transactions = block
            .transactions
            .iter()
            .filter_map(|transaction| map_transaction(self.get_chain(), block.forged_at, transaction))
            .collect::<Vec<Transaction>>();
        Ok(transactions)
    }
}

#[async_trait]
impl<C: Client> ChainTransaction for CardanoClient<C> {
    async fn get_transaction_by_hash(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn Error + Sync + Send>> {
        let transaction = self.get_transaction(&request.hash).await?;
        Ok(transaction.and_then(|transaction| map_transaction(self.get_chain(), transaction.included_at, &transaction.transaction)))
    }
}

#[async_trait]
impl<C: Client> ChainTransactions for CardanoClient<C> {
    async fn get_transactions_by_address(&self, request: TransactionsRequest) -> Result<TransactionsResult, Box<dyn Error + Sync + Send>> {
        let TransactionsRequest { address, limit, .. } = request;
        let history = self.get_address_transactions(&address, limit).await?;
        Ok(TransactionsResult::Transactions(map_transactions_by_address(self.get_chain(), history, limit)))
    }
}
