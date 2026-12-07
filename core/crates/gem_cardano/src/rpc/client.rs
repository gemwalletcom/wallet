use std::error::Error;

use chain_traits::{ChainAddressStatus, ChainPerpetual, ChainProvider, ChainSimulation, ChainStaking, ChainTraits};
use gem_client::{Client, ClientExt};
use primitives::chain::Chain;
use serde::de::DeserializeOwned;

use crate::models::{
    account::BalanceResponse,
    block::{BlockData, GenesisData},
    rpc::{AddressTransactions, Blocks},
    transaction::TransactionBroadcast,
    utxo::{UTXO, UTXOS},
};
use crate::rpc::target::CardanoTarget;
use primitives::graphql::GraphqlData;

#[derive(Debug)]
pub struct CardanoClient<C: Client> {
    client: C,
    chain: Chain,
}

impl<C: Client> CardanoClient<C> {
    pub fn new(client: C) -> Self {
        Self { client, chain: Chain::Cardano }
    }

    pub fn get_chain(&self) -> Chain {
        self.chain
    }

    async fn query<R: DeserializeOwned + Send>(&self, target: CardanoTarget) -> Result<R, Box<dyn Error + Send + Sync>> {
        self.query_optional(target).await?.ok_or_else(|| "missing Cardano GraphQL data".into())
    }

    async fn query_optional<R: DeserializeOwned + Send>(&self, target: CardanoTarget) -> Result<Option<R>, Box<dyn Error + Send + Sync>> {
        let body = target.body();
        let response: GraphqlData<R> = self.client.post(target, &body).await?;
        response.into_data()
    }

    pub(crate) async fn get_tip(&self) -> Result<BlockData, Box<dyn Error + Send + Sync>> {
        self.query(CardanoTarget::Tip).await
    }

    pub async fn get_block(&self, block_number: u64) -> Result<Blocks, Box<dyn Error + Send + Sync>> {
        self.query(CardanoTarget::Block { number: block_number }).await
    }

    pub async fn get_received_transactions(&self, address: &str, limit: usize) -> Result<AddressTransactions, Box<dyn Error + Send + Sync>> {
        self.query(CardanoTarget::ReceivedTransactions { address: address.to_string(), limit }).await
    }

    pub async fn get_sent_transactions(&self, address: &str, limit: usize) -> Result<AddressTransactions, Box<dyn Error + Send + Sync>> {
        self.query(CardanoTarget::SentTransactions { address: address.to_string(), limit }).await
    }

    pub async fn get_transaction(&self, hash: &str) -> Result<AddressTransactions, Box<dyn Error + Send + Sync>> {
        self.query(CardanoTarget::Transaction { hash: hash.to_string() }).await
    }

    pub async fn get_balance(&self, address: &str) -> Result<Option<BalanceResponse>, Box<dyn Error + Send + Sync>> {
        self.query_optional(CardanoTarget::Balance { address: address.to_string() }).await
    }

    pub async fn get_utxos(&self, address: &str) -> Result<UTXOS<Vec<UTXO>>, Box<dyn Error + Send + Sync>> {
        self.query(CardanoTarget::Utxos { address: address.to_string() }).await
    }

    pub async fn get_network_magic(&self) -> Result<GenesisData, Box<dyn Error + Send + Sync>> {
        self.query(CardanoTarget::NetworkMagic).await
    }

    pub async fn broadcast_transaction(&self, data: String) -> Result<Option<TransactionBroadcast>, Box<dyn Error + Send + Sync>> {
        self.query_optional(CardanoTarget::SubmitTransaction { transaction: data }).await
    }
}

impl<C: Client> ChainStaking for CardanoClient<C> {}

impl<C: Client> ChainPerpetual for CardanoClient<C> {}

impl<C: Client> ChainAddressStatus for CardanoClient<C> {}

impl<C: Client> ChainSimulation for CardanoClient<C> {}

impl<C: Client> ChainTraits for CardanoClient<C> {}

impl<C: Client> ChainProvider for CardanoClient<C> {
    fn get_chain(&self) -> Chain {
        self.chain
    }
}

#[cfg(test)]
mod tests {
    use gem_client::testkit::MockClient;

    use super::*;

    #[tokio::test]
    async fn test_get_tip() {
        let client = MockClient::new().with_post(|path, body| {
            assert_eq!(path, "/");
            let request: serde_json::Value = serde_json::from_slice(body).unwrap();
            assert_eq!(request["query"], "{ cardano { tip { number slotNo forgedAt } } }");
            Ok(br#"{"data":{"cardano":{"tip":{"number":13427226,"slotNo":"187400452","forgedAt":"2026-12-03T00:12:31Z"}}}}"#.to_vec())
        });

        let cardano = CardanoClient::new(client);
        let tip = cardano.get_tip().await.unwrap().cardano.tip;
        assert_eq!(tip.number, 13_427_226);
        assert_eq!(tip.slot_no, 187_400_452);
    }

    #[tokio::test]
    async fn test_get_transaction() {
        let client = MockClient::new().with_post(|path, body| {
            assert_eq!(path, "/");
            let request: serde_json::Value = serde_json::from_slice(body).unwrap();
            assert_eq!(request["operationName"], "GetTransactionByHash");
            assert_eq!(request["variables"], serde_json::json!({ "hash": "tx_hash" }));
            Ok(br#"{"data":{"transactions":[{"hash":"tx_hash","includedAt":"2025-12-06T17:35:46Z","inputs":[{"address":"addr1","value":"1000"}],"outputs":[{"address":"addr2","value":"900"}],"fee":"100"}]}}"#.to_vec())
        });

        let transaction = CardanoClient::new(client).get_transaction("tx_hash").await.unwrap().transactions.into_iter().next().unwrap();

        assert_eq!(transaction.transaction.hash, "tx_hash");
        assert_eq!(transaction.included_at.to_string(), "2025-12-06T17:35:46Z");
    }

    #[tokio::test]
    async fn test_query() {
        let rejected = CardanoClient::new(MockClient::new().with_post(|_, _| Ok(br#"{"data":null,"errors":[{"message":"BadInputsUTxO"}]}"#.to_vec())));
        let empty = CardanoClient::new(MockClient::new().with_post(|_, _| Ok(br#"{"data":null}"#.to_vec())));

        assert_eq!(rejected.broadcast_transaction(String::new()).await.unwrap_err().to_string(), "BadInputsUTxO");
        assert_eq!(empty.get_tip().await.unwrap_err().to_string(), "missing Cardano GraphQL data");
    }
}
