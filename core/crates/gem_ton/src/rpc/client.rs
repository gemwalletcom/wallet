use std::error::Error;

use primitives::chain::Chain;

use chain_traits::{ChainAddressStatus, ChainPerpetual, ChainStaking, ChainTraits};
use gem_client::{Client, ClientExt};

use crate::models::{
    AddressInformation, BroadcastTransaction, Chainhead, DnsRecordsResponse, JettonMastersResponse, JettonWalletsResponse, NftCollectionsResponse, NftItemsResponse, RunGetMethodRequest, RunGetMethodResult, SendBocRequest, StackArg,
    TraceByAddressQuery, TraceByBlockQuery, TraceByMessageQuery, TraceByTransactionQuery, TraceResponse, WalletInfo,
    simulation::{TonEmulationRequest, TonEmulationResponse},
};
use crate::rpc::target::TonCenterTarget;

const TONCENTER_V3_BLOCK_LIMIT: usize = 100;
const TONCENTER_SORT_DESC: &str = "desc";
const TONCENTER_SORT_ASC: &str = "asc";

#[derive(Debug)]
pub struct TonClient<C: Client> {
    pub client: C,
}

impl<C: Client> TonClient<C> {
    pub fn new(client: C) -> Self {
        Self { client }
    }

    pub async fn get_master_head(&self) -> Result<Chainhead, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(TonCenterTarget::GetMasterchainInfo).await?)
    }

    pub async fn get_dns_records(&self, domain: &str) -> Result<DnsRecordsResponse, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(TonCenterTarget::GetDnsRecords { domain: domain.to_string() }).await?)
    }

    pub async fn get_token_info(&self, token_id: &str) -> Result<JettonMastersResponse, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(TonCenterTarget::GetJettonMasters { address: token_id.to_string() }).await?)
    }

    pub async fn get_address_information(&self, address: String) -> Result<AddressInformation, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(TonCenterTarget::GetAddressInformation { address }).await?)
    }

    pub async fn get_wallet_information(&self, address: String) -> Result<WalletInfo, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(TonCenterTarget::GetWalletInformation { address }).await?)
    }

    pub async fn broadcast_transaction(&self, data: String) -> Result<BroadcastTransaction, Box<dyn Error + Send + Sync>> {
        Ok(self.client.post(TonCenterTarget::SendBoc, &SendBocRequest { boc: data }).await?)
    }

    pub(crate) async fn emulate_ton_connect(&self, request: &TonEmulationRequest<'_>) -> Result<TonEmulationResponse, Box<dyn Error + Send + Sync>> {
        Ok(self.client.post(TonCenterTarget::EmulateTonConnect, request).await?)
    }

    pub async fn run_get_method(&self, address: &str, method: &str, stack: Vec<StackArg>) -> Result<RunGetMethodResult, Box<dyn Error + Send + Sync>> {
        let request = RunGetMethodRequest {
            address: address.to_string(),
            method: method.to_string(),
            stack,
        };
        Ok(self.client.post(TonCenterTarget::RunGetMethod, &request).await?)
    }

    pub async fn get_traces_by_message(&self, hash: String) -> Result<TraceResponse, Box<dyn Error + Send + Sync>> {
        let query = TraceByMessageQuery { msg_hash: hash, include_actions: true };
        Ok(self.client.get(TonCenterTarget::GetTracesByMessage { query }).await?)
    }

    pub async fn get_traces_by_transaction(&self, hash: String) -> Result<TraceResponse, Box<dyn Error + Send + Sync>> {
        let query = TraceByTransactionQuery { tx_hash: hash, include_actions: true };
        Ok(self.client.get(TonCenterTarget::GetTracesByTransaction { query }).await?)
    }

    pub async fn get_traces_by_masterchain_block(&self, block: u64) -> Result<TraceResponse, Box<dyn Error + Send + Sync>> {
        let query = TraceByBlockQuery {
            mc_seqno: block,
            include_actions: true,
            limit: TONCENTER_V3_BLOCK_LIMIT,
            offset: 0,
            sort: TONCENTER_SORT_ASC,
        };
        Ok(self.client.get(TonCenterTarget::GetTracesByBlock { query }).await?)
    }

    pub async fn get_traces_by_address(&self, address: String, limit: usize) -> Result<TraceResponse, Box<dyn Error + Send + Sync>> {
        let query = TraceByAddressQuery {
            account: address,
            include_actions: true,
            limit,
            offset: 0,
            sort: TONCENTER_SORT_DESC,
        };
        Ok(self.client.get(TonCenterTarget::GetTracesByAddress { query }).await?)
    }

    pub async fn get_jetton_wallets(&self, address: String) -> Result<JettonWalletsResponse, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(TonCenterTarget::GetJettonWallets { owner: address }).await?)
    }

    pub async fn get_nft_items_by_owner(&self, owner_address: &str) -> Result<NftItemsResponse, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(TonCenterTarget::GetNftItemsByOwner { owner: owner_address.to_string() }).await?)
    }

    pub async fn get_nft_item(&self, address: &str) -> Result<NftItemsResponse, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(TonCenterTarget::GetNftItem { address: address.to_string() }).await?)
    }

    pub async fn get_nft_collection(&self, collection_address: &str) -> Result<NftCollectionsResponse, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(TonCenterTarget::GetNftCollection { address: collection_address.to_string() }).await?)
    }
}

impl<C: Client> ChainTraits for TonClient<C> {}
impl<C: Client> ChainPerpetual for TonClient<C> {}
impl<C: Client> ChainAddressStatus for TonClient<C> {}
impl<C: Client> ChainStaking for TonClient<C> {}
impl<C: Client> chain_traits::ChainProvider for TonClient<C> {
    fn get_chain(&self) -> primitives::Chain {
        Chain::Ton
    }
}

#[cfg(test)]
mod tests {
    use chain_traits::ChainTransactionBroadcast;
    use gem_client::testkit::MockClient;
    use primitives::BroadcastOptions;

    use super::*;

    #[tokio::test]
    async fn test_get_address_information_v3() {
        let client = TonClient::mock_with_get("/api/v3/addressInformation?address=account", br#"{"balance":"79349435046","status":"active"}"#);
        assert_eq!(client.get_address_information("account".into()).await.unwrap().balance, "79349435046");
        let client = TonClient::mock_with_get("/api/v3/addressInformation?address=account", br#"{"balance":"0","status":"uninit"}"#);
        assert_eq!(client.get_address_information("account".into()).await.unwrap().balance, "0");
    }

    #[tokio::test]
    async fn test_get_wallet_information_v3() {
        let client = TonClient::mock_with_get("/api/v3/walletInformation?address=account", br#"{"seqno":217,"status":"active"}"#);
        assert_eq!(client.get_wallet_information("account".into()).await.unwrap().seqno, Some(217));
        let client = TonClient::mock_with_get("/api/v3/walletInformation?address=account", br#"{"status":"uninit"}"#);
        assert_eq!(client.get_wallet_information("account".into()).await.unwrap().seqno, None);
    }

    #[tokio::test]
    async fn test_transaction_broadcast_v3() {
        let client = TonClient::new(MockClient::new().with_post(|path, body| {
            assert_eq!(path, "/api/v3/message");
            assert_eq!(body, br#"{"boc":"signed-message"}"#);
            Ok(br#"{"message_hash":"gyjq/7IJ5KpSvZlnwixaS3RjI2xk1+5pup0k++S/yXY=","message_hash_norm":"different-normalized-hash"}"#.to_vec())
        }));
        assert_eq!(
            client.transaction_broadcast("signed-message".into(), BroadcastOptions::default()).await.unwrap(),
            "8328eaffb209e4aa52bd9967c22c5a4b7463236c64d7ee69ba9d24fbe4bfc976"
        );
    }

    #[tokio::test]
    async fn test_run_get_method_v3() {
        let client = TonClient::new(MockClient::new().with_post(|path, body| {
            assert_eq!(path, "/api/v3/runGetMethod");
            assert_eq!(body, br#"{"address":"account","method":"get_wallet_address","stack":[{"type":"slice","value":"te6cc"}]}"#);
            Ok(br#"{"exit_code":0,"stack":[{"type":"cell","value":"te6address"}]}"#.to_vec())
        }));
        let result = client.run_get_method("account", "get_wallet_address", vec![StackArg::slice("te6cc")]).await.unwrap();
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.stack[0].as_cell_bytes(), Some("te6address"));
    }

    #[tokio::test]
    async fn test_v3_error_responses_are_rejected() {
        let client = TonClient::new(MockClient::new().with_post(|_, _| Ok(br#"{"error":"invalid request","code":400}"#.to_vec())));
        assert!(client.run_get_method("account", "seqno", vec![]).await.is_err());
        assert!(client.transaction_broadcast("invalid".into(), BroadcastOptions::default()).await.is_err());
        let client = TonClient::mock_with_get("/api/v3/addressInformation?address=account", br#"{"error":"invalid address"}"#);
        assert!(client.get_address_information("account".into()).await.is_err());
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use std::error::Error;

    use primitives::asset_constants::TON_USDT_TOKEN_ID;

    use crate::{
        address::Address,
        models::StackArg,
        provider::testkit::{TEST_ADDRESS, create_ton_test_client},
    };

    #[tokio::test]
    async fn test_v3_wallet_and_contract_calls() -> Result<(), Box<dyn Error + Send + Sync>> {
        let client = create_ton_test_client();
        client.get_address_information(TEST_ADDRESS.into()).await?.balance.parse::<u64>()?;
        assert!(client.get_wallet_information(TEST_ADDRESS.into()).await?.seqno.is_some());
        let result = client.run_get_method(TEST_ADDRESS, "seqno", vec![]).await?;
        assert_eq!(result.exit_code, 0);
        assert!(result.stack[0].as_num().is_some());
        let result = client.run_get_method(TON_USDT_TOKEN_ID, "get_wallet_address", vec![StackArg::slice(Address::parse(TEST_ADDRESS)?.to_boc_base64()?)]).await?;
        assert_eq!(result.exit_code, 0);
        Address::from_boc_base64(result.stack[0].as_cell_bytes().ok_or("missing jetton wallet address")?)?;
        Ok(())
    }
}
