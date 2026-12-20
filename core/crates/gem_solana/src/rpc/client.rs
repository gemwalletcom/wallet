use crate::{
    STAKE_PROGRAM_ID, SYSVAR_CLOCK_ID,
    jsonrpc::{SolanaAccountEncoding, SolanaDataSlice, SolanaProgramAccountsFilter, SolanaRpc, SolanaRpcConfig, SolanaTokenAccountsFilter},
    models::{
        AccountData, Clock, EpochInfo, InflationRate, ResultTokenInfo, SupplyResult, TokenAccountInfo, ValueResult, VoteAccounts,
        balances::SolanaBalance,
        blockhash::SolanaBlockhashResult,
        prioritization_fee::SolanaPrioritizationFee,
        simulation::SimulateTransactionResult,
        transaction::{BlockTransactions, TransactionSignature},
    },
    rpc::SolanaRpcError,
};
#[cfg(feature = "rpc")]
use gem_client::Client;
use gem_encoding::borsh::BorshDeserialize;
#[cfg(feature = "rpc")]
use gem_jsonrpc::{client::JsonRpcClient, types::JsonRpcError};
use primitives::Chain;
#[cfg(feature = "rpc")]
use serde::de::DeserializeOwned;
use std::error::Error;

#[cfg(feature = "rpc")]
pub struct SolanaClient<C: Client + Clone> {
    client: JsonRpcClient<C>,
    pub chain: Chain,
}

#[cfg(feature = "rpc")]
impl<C: Client + Clone> SolanaClient<C> {
    pub fn new(client: JsonRpcClient<C>) -> Self {
        Self { client, chain: Chain::Solana }
    }

    pub fn get_chain(&self) -> Chain {
        self.chain
    }

    pub async fn get_balance(&self, address: &str) -> Result<SolanaBalance, JsonRpcError> {
        self.client.request(SolanaRpc::GetBalance(address.to_string())).await
    }

    pub async fn get_token_accounts_by_owner(&self, owner: &str, program_id: &str) -> Result<ValueResult<Vec<TokenAccountInfo>>, JsonRpcError> {
        self.client.request(SolanaRpc::GetTokenAccountsByOwner(owner.to_string(), SolanaTokenAccountsFilter::ProgramId(program_id.to_string()))).await
    }

    pub async fn get_epoch_info(&self) -> Result<EpochInfo, JsonRpcError> {
        self.client.request(SolanaRpc::GetEpochInfo(SolanaRpcConfig::Confirmed)).await
    }

    pub async fn get_token_accounts_by_mint(&self, owner: &str, mint: &str) -> Result<ValueResult<Vec<TokenAccountInfo>>, JsonRpcError> {
        self.client.request(SolanaRpc::GetTokenAccountsByOwner(owner.to_string(), SolanaTokenAccountsFilter::Mint(mint.to_string()))).await
    }

    pub async fn get_transaction<T: DeserializeOwned + Send>(&self, signature: &str) -> Result<Option<T>, JsonRpcError> {
        self.client.request(SolanaRpc::GetTransaction(signature.to_string())).await
    }

    pub async fn get_signatures_for_address(&self, address: &str, limit: usize) -> Result<Vec<TransactionSignature>, JsonRpcError> {
        self.client.request(SolanaRpc::GetSignaturesForAddress { address: address.to_string(), limit }).await
    }

    pub async fn get_genesis_hash(&self) -> Result<String, JsonRpcError> {
        self.client.request(SolanaRpc::GetGenesisHash).await
    }

    pub async fn get_slot(&self) -> Result<u64, JsonRpcError> {
        self.client.request(SolanaRpc::GetSlot(SolanaRpcConfig::Confirmed)).await
    }

    pub async fn get_latest_blockhash(&self) -> Result<SolanaBlockhashResult, JsonRpcError> {
        self.client.request(SolanaRpc::GetLatestBlockhash(SolanaRpcConfig::Confirmed)).await
    }

    pub async fn get_multiple_accounts(&self, addresses: Vec<String>) -> Result<ValueResult<Vec<Option<AccountData>>>, JsonRpcError> {
        self.client.request(SolanaRpc::GetMultipleAccounts(addresses)).await
    }

    pub async fn get_multiple_accounts_slice(&self, addresses: Vec<String>, slice: SolanaDataSlice) -> Result<ValueResult<Vec<Option<AccountData>>>, JsonRpcError> {
        self.client.request(SolanaRpc::GetMultipleAccountsSlice(addresses, slice)).await
    }

    pub async fn get_staking_balance(&self, address: &str) -> Result<Vec<TokenAccountInfo>, JsonRpcError> {
        let filters = vec![SolanaProgramAccountsFilter::Memcmp { offset: 12, bytes: address.to_string() }];
        self.client.request(SolanaRpc::GetProgramAccounts(STAKE_PROGRAM_ID.to_string(), filters)).await
    }

    pub async fn get_vote_accounts(&self, keep_unstaked_delinquents: bool) -> Result<VoteAccounts, JsonRpcError> {
        self.client.request(SolanaRpc::GetVoteAccounts { keep_unstaked_delinquents }).await
    }

    pub async fn get_inflation_rate(&self) -> Result<InflationRate, JsonRpcError> {
        self.client.request(SolanaRpc::GetInflationRate).await
    }

    pub async fn get_supply(&self) -> Result<SupplyResult, JsonRpcError> {
        self.client.request(SolanaRpc::GetSupply).await
    }

    pub async fn broadcast_transaction(&self, data: String, skip_preflight: Option<bool>) -> Result<String, SolanaRpcError> {
        self.client.request_with_error(SolanaRpc::SendTransaction { data, skip_preflight }).await
    }

    pub async fn simulate_encoded_transaction(&self, encoded_transaction: &str, accounts: Vec<String>) -> Result<ValueResult<SimulateTransactionResult>, JsonRpcError> {
        self.client
            .request(SolanaRpc::SimulateTransaction {
                data: encoded_transaction.to_string(),
                accounts,
            })
            .await
    }

    pub async fn get_recent_prioritization_fees(&self) -> Result<Vec<SolanaPrioritizationFee>, JsonRpcError> {
        self.client.request(SolanaRpc::GetRecentPrioritizationFees(Vec::new())).await
    }

    pub async fn get_token_mint_info(&self, token_mint: &str) -> Result<ResultTokenInfo, JsonRpcError> {
        self.client.request(SolanaRpc::GetAccountInfo(token_mint.to_string(), SolanaAccountEncoding::JsonParsed)).await
    }

    pub(crate) async fn get_account_info_base64(&self, address: &str) -> Result<ValueResult<Option<AccountData>>, JsonRpcError> {
        self.client.request(SolanaRpc::GetAccountInfo(address.to_string(), SolanaAccountEncoding::Base64)).await
    }

    pub async fn get_clock(&self) -> Result<Clock, Box<dyn Error + Send + Sync>> {
        let account = self.get_account_info_base64(SYSVAR_CLOCK_ID).await?.value.ok_or("clock sysvar not available")?;
        Ok(Clock::try_from_slice(&account.decoded_data()?)?)
    }

    pub async fn get_block_transactions(&self, slot: u64) -> Result<BlockTransactions, JsonRpcError> {
        self.client.request(SolanaRpc::GetBlock(slot)).await
    }

    pub async fn get_token_accounts(&self, address: &str, token_mints: &[String]) -> Result<Vec<ValueResult<Vec<TokenAccountInfo>>>, Box<dyn Error + Send + Sync>> {
        let requests: Vec<SolanaRpc> = token_mints.iter().map(|mint| SolanaRpc::GetTokenAccountsByOwner(address.to_string(), SolanaTokenAccountsFilter::Mint(mint.clone()))).collect();
        Ok(self.client.requests(requests).await?.take_all()?)
    }
}

#[cfg(test)]
mod tests {
    use crate::models::ResultTokenInfo;
    use primitives::testkit::json_rpc::load_json_rpc_result;

    #[test]
    fn test_decode_token_data() {
        let result = load_json_rpc_result::<ResultTokenInfo>(include_str!("../../testdata/pyusd_mint.json"));
        assert_eq!(result.value.data.parsed.info.decimals, 6);

        let result = load_json_rpc_result::<ResultTokenInfo>(include_str!("../../testdata/usdc_mint.json"));
        assert_eq!(result.value.data.parsed.info.decimals, 6);
    }
}
