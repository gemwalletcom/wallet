use chain_traits::ChainSimulation;
use gem_client::{ClientError, testkit::MockClient};
use gem_encoding::encode_base64;
use gem_jsonrpc::JsonRpcClient;
use primitives::{SimulationInput, SimulationResult};

use crate::{
    CompiledInstruction, Pubkey, SolanaClient, USDC_TOKEN_MINT,
    instructions::program_ids::token_program,
    models::{AccountData, TokenDelegate},
    rpc::SolanaProvider,
    testkit::{mock_v0_transaction, test_wallet_pubkey},
    types::MessageAddressTableLookup,
};

pub(crate) struct MockSimulationNode {
    pub(crate) first_simulation: Option<&'static str>,
    pub(crate) second_simulation_error: Option<&'static str>,
    pub(crate) accounts_before: usize,
    pub(crate) lookups: Vec<MessageAddressTableLookup>,
}

impl Default for MockSimulationNode {
    fn default() -> Self {
        Self {
            first_simulation: Some("null"),
            second_simulation_error: None,
            accounts_before: 2,
            lookups: vec![],
        }
    }
}

impl MockSimulationNode {
    pub(crate) async fn simulate_approval(self) -> Option<SimulationResult> {
        let wallet = test_wallet_pubkey();
        let mint = Pubkey::from_base58(USDC_TOKEN_MINT).unwrap();
        let token = |delegate| serde_json::to_string(&AccountData::mock_token_account(&mint, &wallet, delegate, None)).unwrap();
        let before = format!(r#"{{"jsonrpc":"2.0","id":1,"result":{{"value":[{}]}}}}"#, ["null".to_string(), token(None)][..self.accounts_before].join(","));
        let simulated = |error: &str, accounts: String| format!(r#"{{"jsonrpc":"2.0","id":1,"result":{{"value":{{"err":{error},"fee":5000,"accounts":[{accounts}]}}}}}}"#);
        let first = self.first_simulation.map(|error| simulated(error, serde_json::to_string(&AccountData::mock()).unwrap()));
        let second = match self.second_simulation_error {
            None => simulated("null", format!("null,{}", token(Some(TokenDelegate { address: Pubkey::mock(3), amount: u64::MAX })))),
            Some(error) => simulated(error, "null,null".to_string()),
        };
        let incomplete = simulated("null", "null".to_string());
        let approved_account = Pubkey::mock(2).to_base58();
        let wallet_request = format!(r#""addresses":["{wallet}"]"#);
        let has_accounts_before = self.accounts_before > 0;
        let client = MockClient::new().with_post(move |_, body| {
            let body = std::str::from_utf8(body).unwrap();
            let response = match body {
                body if body.contains("getMultipleAccounts") => has_accounts_before.then(|| before.clone()),
                body if body.contains(&wallet_request) => first.clone(),
                body if !body.contains(&approved_account) => Some(incomplete.clone()),
                _ => Some(second.clone()),
            };
            response.map(String::into_bytes).ok_or(ClientError::Http { status: 503, body: vec![] })
        });
        let transaction = mock_v0_transaction(vec![wallet, token_program(), Pubkey::mock(2)], vec![CompiledInstruction::mock(1, vec![2], vec![])], self.lookups);
        SolanaProvider::new(SolanaClient::new(JsonRpcClient::new(client)))
            .simulate_transaction(SimulationInput {
                encoded_transaction: encode_base64(&transaction.serialize().unwrap()),
                signer_address: Some(wallet.to_base58()),
            })
            .await
            .ok()
    }
}
