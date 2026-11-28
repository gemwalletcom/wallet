use gem_client::{Client as Transport, ClientError, ClientExt};

use crate::model::{Items, NftPage, NftQuery, PageQuery};
use crate::target::BlockscoutTarget;
use crate::{Address, NftInstance, NftItem, Token, TokenBalance, TokenTransfer, Transaction};

pub struct Client<C: Transport> {
    client: C,
    chain_id: u64,
    api_key: String,
}

impl<C: Transport> Client<C> {
    pub fn new(client: C, chain_id: u64, api_key: String) -> Self {
        Self { client, chain_id, api_key }
    }

    pub async fn get_address(&self, address: &str) -> Result<Address, ClientError> {
        let target = BlockscoutTarget::Address {
            chain_id: self.chain_id,
            address: address.to_string(),
        };
        self.client.get(target).query(&self.api_key_query()).await
    }

    pub async fn get_transactions(&self, address: &str, limit: usize) -> Result<Vec<Transaction>, ClientError> {
        let target = BlockscoutTarget::Transactions {
            chain_id: self.chain_id,
            address: address.to_string(),
            query: PageQuery::newest(limit),
        };
        Ok(self.client.get::<Items<Transaction>>(target).query(&self.api_key_query()).await?.items)
    }

    pub async fn get_token_transfers(&self, address: &str, limit: usize) -> Result<Vec<TokenTransfer>, ClientError> {
        let target = BlockscoutTarget::TokenTransfers {
            chain_id: self.chain_id,
            address: address.to_string(),
            query: PageQuery::newest(limit),
        };
        Ok(self.client.get::<Items<TokenTransfer>>(target).query(&self.api_key_query()).await?.items)
    }

    pub async fn get_token_balances(&self, address: &str) -> Result<Vec<TokenBalance>, ClientError> {
        let target = BlockscoutTarget::TokenBalances {
            chain_id: self.chain_id,
            address: address.to_string(),
        };
        self.client.get(target).query(&self.api_key_query()).await
    }

    pub async fn get_address_nfts(&self, address: &str, limit: usize) -> Result<Vec<NftItem>, ClientError> {
        let mut items = Vec::new();
        let mut page = None;

        loop {
            let target = BlockscoutTarget::AddressNfts {
                chain_id: self.chain_id,
                address: address.to_string(),
                query: NftQuery::new(page),
            };
            let response: NftPage = self.client.get(target).query(&self.api_key_query()).await?;
            let is_empty = response.items.is_empty();
            items.extend(response.items);

            match response.next_page_params {
                Some(next_page) if !is_empty && items.len() < limit => page = Some(next_page),
                _ => break,
            }
        }

        items.truncate(limit);
        Ok(items)
    }

    pub async fn get_token(&self, address: &str) -> Result<Token, ClientError> {
        let target = BlockscoutTarget::Token {
            chain_id: self.chain_id,
            address: address.to_string(),
        };
        self.client.get(target).query(&self.api_key_query()).await
    }

    pub async fn get_nft_instance(&self, address: &str, token_id: &str) -> Result<NftInstance, ClientError> {
        let target = BlockscoutTarget::TokenInstance {
            chain_id: self.chain_id,
            address: address.to_string(),
            token_id: token_id.to_string(),
        };
        self.client.get(target).query(&self.api_key_query()).await
    }

    fn api_key_query(&self) -> [(&'static str, &str); 1] {
        [("apikey", self.api_key.as_str())]
    }
}

#[cfg(test)]
mod tests {
    use gem_client::testkit::MockClient;
    use num_bigint::BigUint;

    use super::*;
    use crate::testkit::{ADDRESS, ADDRESS_NFTS, ADDRESS_NFTS_LAST_PAGE, ADDRESS_SCAM, NFT_COLLECTION, NFT_INSTANCE, TOKEN_BALANCES, TOKEN_TRANSFERS, TRANSACTIONS};

    #[tokio::test]
    async fn test_get_transactions() {
        let client = Client::new(
            MockClient::new().with_get(|path| {
                let response = match path {
                    "/1/api/v2/addresses/0x123/transactions?sort=block_number&order=desc&items_count=3&apikey=key" => TRANSACTIONS,
                    "/1/api/v2/addresses/0x123/token-transfers?sort=block_number&order=desc&items_count=3&apikey=key" => TOKEN_TRANSFERS,
                    _ => panic!("unexpected path: {path}"),
                };
                Ok(response.as_bytes().to_vec())
            }),
            1,
            "key".to_string(),
        );

        let transactions = client.get_transactions("0x123", 3).await.unwrap();
        let transfers = client.get_token_transfers("0x123", 3).await.unwrap();

        assert_eq!(
            transactions,
            vec![
                Transaction {
                    hash: "0xnormal".to_string(),
                    block_number: 10
                },
                Transaction {
                    hash: "0xshared".to_string(),
                    block_number: 8
                }
            ]
        );
        assert_eq!(
            transfers,
            vec![
                TokenTransfer {
                    transaction_hash: "0xtoken".to_string(),
                    block_number: 11
                },
                TokenTransfer {
                    transaction_hash: "0xshared".to_string(),
                    block_number: 8
                }
            ]
        );
    }

    #[tokio::test]
    async fn test_get_token_balances() {
        let client = Client::new(
            MockClient::new().with_get(|path| {
                assert_eq!(path, "/1/api/v2/addresses/0x123/token-balances?apikey=key");
                Ok(TOKEN_BALANCES.as_bytes().to_vec())
            }),
            1,
            "key".to_string(),
        );

        let balances = client.get_token_balances("0x123").await.unwrap();

        assert_eq!(balances.len(), 4);
        assert_eq!(balances[0].value, BigUint::from(42u8));
        assert_eq!(balances[2].token.reputation.as_deref(), Some("spam"));
        assert_eq!(balances[3].token.token_type, "ERC-721");
    }

    #[tokio::test]
    async fn test_get_address() {
        let client = Client::new(
            MockClient::new().with_get(|path| {
                let response = match path {
                    "/1/api/v2/addresses/0xd9A1C3788D81257612E2581A6ea0aDa244853a91?apikey=key" => ADDRESS_SCAM,
                    "/1/api/v2/addresses/0x00000000219ab540356cBB839Cbe05303d7705Fa?apikey=key" => ADDRESS,
                    _ => panic!("unexpected path: {path}"),
                };
                Ok(response.as_bytes().to_vec())
            }),
            1,
            "key".to_string(),
        );

        assert_eq!(client.get_address("0xd9A1C3788D81257612E2581A6ea0aDa244853a91").await.unwrap(), Address { is_scam: true });
        assert_eq!(client.get_address("0x00000000219ab540356cBB839Cbe05303d7705Fa").await.unwrap(), Address { is_scam: false });
    }

    #[tokio::test]
    async fn test_get_address_nfts_follows_pages_up_to_the_limit() {
        let client = Client::new(
            MockClient::new().with_get(|path| {
                let response = match path {
                    "/5042/api/v2/addresses/0x123/nft?type=ERC-721%2CERC-1155&apikey=key" => ADDRESS_NFTS,
                    "/5042/api/v2/addresses/0x123/nft?type=ERC-721%2CERC-1155&token_type=ERC-721&token_contract_address_hash=0xb856127c2371b396f92993814d8f64c3204911de&token_id=202640&items_count=50&apikey=key" => ADDRESS_NFTS_LAST_PAGE,
                    _ => panic!("unexpected path: {path}"),
                };
                Ok(response.as_bytes().to_vec())
            }),
            5042,
            "key".to_string(),
        );

        let items = client.get_address_nfts("0x123", 3).await.unwrap();
        let first_page = client.get_address_nfts("0x123", 1).await.unwrap();

        assert_eq!(items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), vec!["202689", "202688", "202687"]);
        assert_eq!(items[0].token.address_hash, "0xB856127c2371B396f92993814d8F64c3204911dE");
        assert_eq!(first_page.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), vec!["202689"]);
    }

    #[tokio::test]
    async fn test_get_nft_collection_and_instance() {
        let client = Client::new(
            MockClient::new().with_get(|path| {
                let response = match path {
                    "/5042/api/v2/tokens/0xB856/instances/1?apikey=key" => NFT_INSTANCE,
                    "/5042/api/v2/tokens/0xB856?apikey=key" => NFT_COLLECTION,
                    _ => panic!("unexpected path: {path}"),
                };
                Ok(response.as_bytes().to_vec())
            }),
            5042,
            "key".to_string(),
        );

        let token = client.get_token("0xB856").await.unwrap();
        let instance = client.get_nft_instance("0xB856", "1").await.unwrap();

        assert_eq!(token.name.as_deref(), Some("The Arc Begins"));
        assert_eq!(token.token_type, "ERC-721");
        let metadata = instance.metadata.unwrap();
        assert_eq!(metadata.name.as_deref(), Some("The Arc Begins"));
        assert_eq!(metadata.attributes.unwrap().len(), 6);
        assert_eq!(instance.image_url.as_deref(), Some("https://dweb.link/ipfs/bafybeidl35yu2hne4jems3wmdqn7vqbda4xdre63bmjgngmiezzw2cwprm"));
    }
}
