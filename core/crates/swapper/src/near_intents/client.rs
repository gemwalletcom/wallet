use crate::{SwapperError, config::get_swap_proxy_url};
use gem_client::{Client, ClientError, ClientExt};
use std::{collections::HashMap, fmt::Debug};

use super::model::{ExplorerTransaction, ExplorerTransactionsQuery, QuoteRequest, QuoteResponse, QuoteResponseError, StatusQuery, StatusResponse, SwapTransaction};
use super::target::{NearIntentsExplorerTarget, NearIntentsTarget};

const TRANSACTIONS_SEARCH_LIMIT: usize = 10;

pub fn base_url() -> String {
    get_swap_proxy_url("near-intents/1click")
}

pub fn explorer_url() -> String {
    get_swap_proxy_url("near-intents/explorer")
}

#[derive(Clone, Debug)]
pub struct NearIntentsClient<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    client: C,
    api_token: Option<String>,
}

impl<C> NearIntentsClient<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    pub fn new(client: C, api_key: Option<String>) -> Self {
        Self { client, api_token: api_key }
    }

    fn build_headers(&self) -> HashMap<String, String> {
        self.api_token.as_ref().map(|token| HashMap::from([(String::from("Authorization"), format!("Bearer {token}"))])).unwrap_or_default()
    }

    pub async fn get_quote(&self, request: &QuoteRequest) -> Result<QuoteResponse, SwapperError> {
        let response = self.client.post(NearIntentsTarget::Quote, request).headers(self.build_headers()).await;
        response.map_err(ClientError::decode_body::<QuoteResponseError>).map_err(SwapperError::from)
    }

    pub async fn get_status(&self, deposit_address: &str, deposit_memo: Option<&str>) -> Result<Option<SwapTransaction>, SwapperError> {
        let query = StatusQuery {
            deposit_address: deposit_address.to_string(),
            deposit_memo: deposit_memo.map(str::to_string),
        };
        match self.client.get::<StatusResponse>(NearIntentsTarget::Status { query }).headers(self.build_headers()).await {
            Ok(response) => Ok(Some(response.into())),
            Err(error) if error.status() == Some(404) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

#[derive(Debug)]
pub struct NearIntentsExplorer<C: Client> {
    client: C,
}

impl<C: Client + Send + Sync + Debug> NearIntentsExplorer<C> {
    pub fn new(client: C) -> Self {
        Self { client }
    }

    pub async fn search_transaction(&self, hash: &str) -> Result<Option<SwapTransaction>, SwapperError> {
        let query = ExplorerTransactionsQuery {
            search: hash.to_string(),
            number_of_transactions: TRANSACTIONS_SEARCH_LIMIT,
        };
        let transactions: Vec<ExplorerTransaction> = self.client.get(NearIntentsExplorerTarget::Transactions { query }).await?;
        Ok(transactions
            .into_iter()
            .find(|transaction| transaction.origin_chain_tx_hashes.iter().any(|h| h.eq_ignore_ascii_case(hash)))
            .map(|transaction| transaction.swap))
    }
}

#[cfg(test)]
mod tests {
    use gem_client::testkit::MockClient;

    use super::*;

    const DEPOSIT_ADDRESS: &str = "0x5d4A8B7d32f42C6a1aFC0a55867ad17C2278e86C";

    fn explorer() -> NearIntentsExplorer<MockClient> {
        NearIntentsExplorer::new(MockClient::new().with_get(|_| Ok(include_bytes!("testdata/tx_status_polygon_usdc_to_litecoin.json").to_vec())))
    }

    #[tokio::test]
    async fn test_get_status() {
        let client = NearIntentsClient::new(
            MockClient::new().with_get(|path| match path {
                "/v0/status?depositAddress=known&depositMemo=253683605" => Ok(include_bytes!("testdata/status_polygon_usdc_to_litecoin.json").to_vec()),
                "/v0/status?depositAddress=unknown" => Err(ClientError::Http { status: 404, body: vec![] }),
                _ => Err(ClientError::Http { status: 500, body: vec![] }),
            }),
            None,
        );

        assert_eq!(client.get_status("known", Some("253683605")).await.unwrap().unwrap().status, "SUCCESS");
        assert!(client.get_status("unknown", None).await.unwrap().is_none());
        assert!(client.get_status("failing", None).await.is_err());
    }

    #[tokio::test]
    async fn test_search_transaction_requires_origin_hash() {
        let explorer = explorer();

        assert!(explorer.search_transaction("0x6a083d43a80f236ba5952dfdccaf99e3935a1dadef7d9f55e64857cccd2ac408").await.unwrap().is_some());
        assert!(explorer.search_transaction(DEPOSIT_ADDRESS).await.unwrap().is_none());
    }
}
