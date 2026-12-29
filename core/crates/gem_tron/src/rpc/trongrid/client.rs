use crate::rpc::trongrid::{
    model::{Data, TransactionsQuery, TronGridAccount, TronGridInternalTransaction},
    target::TronGridTarget,
};
use gem_client::{Client, ClientError, ClientExt};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::error::Error;
use std::result::Result;

const TRANSACTIONS_PAGE_SIZE: usize = 200;
const API_KEY_HEADER: &str = "TRON-PRO-API-KEY";

#[derive(Clone)]
pub struct TronGridClient<C: Client> {
    client: C,
    api_key: Option<String>,
}

impl<C: Client> TronGridClient<C> {
    pub fn new(client: C, api_key: String) -> Self {
        Self {
            client,
            api_key: (!api_key.is_empty()).then_some(api_key),
        }
    }

    fn headers(&self) -> HashMap<String, String> {
        self.api_key.as_ref().map(|api_key| HashMap::from([(API_KEY_HEADER.to_string(), api_key.clone())])).unwrap_or_default()
    }

    async fn send<R: DeserializeOwned + Send>(&self, target: TronGridTarget) -> Result<R, ClientError> {
        self.client.get(target).headers(self.headers()).await
    }

    async fn get_transaction_pages<T: DeserializeOwned + Send>(&self, address: &str, limit: usize, page_size: usize, target: impl Fn(String, TransactionsQuery) -> TronGridTarget) -> Result<Vec<T>, Box<dyn Error + Send + Sync>> {
        if limit == 0 {
            return Ok(Vec::new());
        }

        let mut transactions = Vec::new();
        let mut fingerprint = None;
        let max_pages = limit.div_ceil(page_size);

        for _ in 0..max_pages {
            let page_limit = (limit - transactions.len()).min(page_size);
            let query = TransactionsQuery {
                limit: page_limit,
                fingerprint: fingerprint.clone(),
            };
            let page: Data<Vec<T>> = self.send(target(address.to_string(), query)).await?;
            let is_empty = page.data.is_empty();

            transactions.extend(page.data);
            if transactions.len() >= limit || is_empty {
                break;
            }

            let Some(next_fingerprint) = page.meta.and_then(|meta| meta.fingerprint) else {
                break;
            };
            fingerprint = Some(next_fingerprint);
        }

        transactions.truncate(limit);
        Ok(transactions)
    }

    pub async fn get_transactions<T: DeserializeOwned + Send>(&self, address: &str, limit: usize) -> Result<Vec<T>, Box<dyn Error + Send + Sync>> {
        self.get_transaction_pages(address, limit, TRANSACTIONS_PAGE_SIZE, |address, query| TronGridTarget::GetTransactions { address, query }).await
    }

    pub async fn get_trc20_transactions<T: DeserializeOwned + Send>(&self, address: &str, limit: usize) -> Result<Vec<T>, Box<dyn Error + Send + Sync>> {
        self.get_transaction_pages(address, limit, TRANSACTIONS_PAGE_SIZE, |address, query| TronGridTarget::GetTrc20Transactions { address, query })
            .await
    }

    pub async fn get_internal_transactions(&self, address: &str, limit: usize) -> Result<Vec<TronGridInternalTransaction>, Box<dyn Error + Send + Sync>> {
        self.get_transaction_pages(address, limit, TRANSACTIONS_PAGE_SIZE, |address, query| TronGridTarget::GetInternalTransactions { address, query })
            .await
    }

    pub async fn get_accounts(&self, address: &str) -> Result<Data<Vec<TronGridAccount>>, Box<dyn Error + Send + Sync>> {
        Ok(self.send(TronGridTarget::GetAccount { address: address.to_string() }).await?)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use gem_client::testkit::MockClient;

    use super::*;
    use crate::rpc::trongrid::model::TronGridTransaction;

    const TRANSACTIONS_RESPONSE: &str = include_str!("../../../testdata/transactions_by_address.json");
    const TRANSACTIONS_PAGE_2_RESPONSE: &str = include_str!("../../../testdata/transactions_by_address_page_2.json");

    #[tokio::test]
    async fn test_get_transaction_pages() {
        let paths = Arc::new(Mutex::new(Vec::new()));
        let paths_handler = paths.clone();
        let client = TronGridClient::new(
            MockClient::new().with_get(move |path| {
                paths_handler.lock().unwrap().push(path.to_string());
                if path.contains("fingerprint=") {
                    Ok(TRANSACTIONS_PAGE_2_RESPONSE.as_bytes().to_vec())
                } else {
                    Ok(TRANSACTIONS_RESPONSE.as_bytes().to_vec())
                }
            }),
            String::new(),
        );

        let transactions: Vec<TronGridTransaction> = client.get_transaction_pages("address", 6, 4, |address, query| TronGridTarget::GetTransactions { address, query }).await.unwrap();

        assert_eq!(transactions.len(), 6);
        assert_eq!(transactions.last().unwrap().transaction_id, "page-two-transaction-2");
        assert_eq!(
            *paths.lock().unwrap(),
            vec![
                "/v1/accounts/address/transactions?limit=4",
                "/v1/accounts/address/transactions?limit=2&fingerprint=2NgPQPX6mkxX1nyEcdNgHL1S2oc6C2YNniHptY2Nbq9Ja5fetDtG2WmdZHJ6LSz5JcuhU5ofSuCDwavxdAmdx4HY3kqMowHJwVn1V9kHL4MLPEgGQSNYpmjSu9z6tWbuTpaLashp8XLgJgxbyK1kTinb6THXLug265TJGCo9LU4VbEDG8kbG9AgpSsQqcSm3AxRhcu56RqnsdVDTTM4gTjJ1uRc",
            ]
        );
    }
}
