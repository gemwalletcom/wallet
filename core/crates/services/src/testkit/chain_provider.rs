use std::error::Error;

use async_trait::async_trait;
use chain_traits::{
    ChainAccount, ChainAddressStatus, ChainBalances, ChainBlockTransactions, ChainPerpetual, ChainProvider, ChainSimulation, ChainStaking, ChainState, ChainToken, ChainTraits, ChainTransaction, ChainTransactionBroadcast,
    ChainTransactionLoad, ChainTransactionState, ChainTransactions, TransactionsRequest, TransactionsResult,
};
use primitives::{AddressStatus, Asset, AssetBalance, AssetBalanceChange, Chain, Transaction, TransactionIdRequest};

pub(crate) struct StaticChainProvider {
    pub(crate) chain: Chain,
    pub(crate) tokens: Vec<Asset>,
    pub(crate) balances: Vec<AssetBalance>,
    pub(crate) balance_changes: Vec<AssetBalanceChange>,
    pub(crate) statuses: Vec<AddressStatus>,
    pub(crate) transactions: Vec<Transaction>,
}

impl StaticChainProvider {
    pub(crate) fn mock() -> Self {
        Self {
            chain: Chain::Ethereum,
            tokens: vec![],
            balances: vec![],
            balance_changes: vec![],
            statuses: vec![],
            transactions: vec![],
        }
    }
}

impl ChainProvider for StaticChainProvider {
    fn get_chain(&self) -> Chain {
        self.chain
    }
}

#[async_trait]
impl ChainBalances for StaticChainProvider {
    async fn get_balance_assets(&self, _address: String) -> Result<Option<Vec<AssetBalance>>, Box<dyn Error + Send + Sync>> {
        Ok(Some(self.balances.clone()))
    }

    async fn get_balance_changes(&self, _address: String, _limit: usize) -> Result<Vec<AssetBalanceChange>, Box<dyn Error + Send + Sync>> {
        Ok(self.balance_changes.clone())
    }
}

#[async_trait]
impl ChainToken for StaticChainProvider {
    async fn get_token_data(&self, token_id: String) -> Result<Asset, Box<dyn Error + Sync + Send>> {
        self.tokens
            .iter()
            .find(|asset| asset.id.token_id.as_ref() == Some(&token_id))
            .cloned()
            .ok_or_else(|| format!("token {token_id} not found").into())
    }
}

#[async_trait]
impl ChainTransactions for StaticChainProvider {
    async fn get_transactions_by_address(&self, _request: TransactionsRequest) -> Result<TransactionsResult, Box<dyn Error + Sync + Send>> {
        Ok(TransactionsResult::TransactionRequests(self.transactions.iter().map(|transaction| transaction.id.clone().into()).collect()))
    }
}

#[async_trait]
impl ChainState for StaticChainProvider {
    async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Sync + Send>> {
        Ok(None)
    }

    async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Sync + Send>> {
        Ok(0)
    }
}

#[async_trait]
impl ChainStaking for StaticChainProvider {}

#[async_trait]
impl ChainTransactionBroadcast for StaticChainProvider {}

#[async_trait]
impl ChainTransaction for StaticChainProvider {
    async fn get_transaction_by_hash(&self, request: TransactionIdRequest) -> Result<Option<Transaction>, Box<dyn Error + Sync + Send>> {
        Ok(self.transactions.iter().find(|transaction| transaction.id.hash == request.hash).cloned())
    }
}

#[async_trait]
impl ChainBlockTransactions for StaticChainProvider {}

#[async_trait]
impl ChainTransactionState for StaticChainProvider {}

#[async_trait]
impl ChainAccount for StaticChainProvider {}

#[async_trait]
impl ChainPerpetual for StaticChainProvider {}

#[async_trait]
impl ChainTransactionLoad for StaticChainProvider {}

#[async_trait]
impl ChainAddressStatus for StaticChainProvider {
    async fn get_address_status(&self, _address: String) -> Result<Vec<AddressStatus>, Box<dyn Error + Sync + Send>> {
        Ok(self.statuses.clone())
    }
}

#[async_trait]
impl ChainSimulation for StaticChainProvider {}

#[async_trait]
impl ChainTraits for StaticChainProvider {}
