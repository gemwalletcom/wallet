pub mod client;
pub mod error;
pub mod model;
mod public_key;
mod rules;
pub mod sign_message;
pub mod signer;
pub(crate) mod simulation;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use gem_wallet_connect::{WalletConnectVerifier, validate_domain, validate_sign_message_account};
use primitives::{Account, ApplicationMetadata, Chain, DateTime, Platform, Wallet, WalletConnection, WalletConnectionSession, WalletConnectionSessionProposal, WalletConnectionVerificationStatus};

use crate::application;
use crate::config::docs::DocsUrl;
use crate::config::wallet_connect::supported_chains;
use crate::gateway::GemGateway;
use crate::models::list::{GemGroup, GemGroupList, GemListItem};
use crate::models::state::GemListPhase;
use crate::services::assets::GemAssetsService;
use crate::services::empty_state::{GemEmptyStateKind, empty_state};
use crate::services::error::GemServiceError;
use crate::services::scan::GemScanService;
use crate::services::scan::rules::{self as scan_rules, SignMessageVerdict};
use crate::services::simulation::GemSimulationService;
use crate::services::wallet_session::GemWalletSessionService;
use gem_wallet_connect::{
    WalletConnectAction, WalletConnectChainOperation, WalletConnectRequest, WalletConnectRequestHandler, WalletConnectResponseHandler, WalletConnectTransaction, WalletConnectTransactionType, config_session_properties, decode_sign_message,
};
use wallet_connect_protocol::sign::Reason;

pub use client::{GemWalletConnectAuthMessage, GemWalletConnectAuthentication, GemWalletConnectClient, GemWalletConnectEvent, GemWalletConnectListener, GemWalletConnectProposal, GemWalletConnectRelay, wallet_connect_relay};
pub use error::GemWalletConnectError;
pub use model::{
    GemConnection, GemConnectionDetails, GemConnectionsView, GemSessionApproval, GemSessionProposal, GemWalletConnectAuthAccount, GemWalletConnectFailure, GemWalletConnectMessageRequest, GemWalletConnectOutcome,
    GemWalletConnectRejectionReason, GemWalletConnectResponse, GemWalletConnectSessionRequest, GemWalletConnectTransactionAction, GemWalletConnectTransactionRequest,
};
pub use sign_message::{GemSignMessagePreview, GemSignMessageService};
pub use signer::GemWalletConnectSigner;
pub use store::GemConnectionStore;

#[derive(uniffi::Object)]
pub struct GemWalletConnectService {
    simulation: Arc<GemSimulationService>,
    scanner: Arc<GemScanService>,
    store: Arc<dyn GemConnectionStore>,
    signer: Arc<dyn GemWalletConnectSigner>,
    session: Arc<GemWalletSessionService>,
    assets: Arc<GemAssetsService>,
    gateway: Arc<GemGateway>,
    seen_messages: Mutex<Vec<String>>,
    platform: Platform,
}

const SEEN_MESSAGES_LIMIT: usize = 512;

#[uniffi::export]
impl GemWalletConnectService {
    #[uniffi::constructor]
    pub fn new(
        simulation: Arc<GemSimulationService>,
        scanner: Arc<GemScanService>,
        store: Arc<dyn GemConnectionStore>,
        signer: Arc<dyn GemWalletConnectSigner>,
        session: Arc<GemWalletSessionService>,
        assets: Arc<GemAssetsService>,
        gateway: Arc<GemGateway>,
        platform: Platform,
    ) -> Self {
        Self {
            simulation,
            scanner,
            store,
            signer,
            session,
            assets,
            gateway,
            seen_messages: Mutex::new(Vec::new()),
            platform,
        }
    }

    pub async fn has_sessions(&self) -> Result<bool, GemServiceError> {
        Ok(!self.store.get_sessions().await?.is_empty())
    }

    pub async fn prepare_session_proposal(
        &self,
        required_chain_ids: Vec<String>,
        optional_chain_ids: Vec<String>,
        metadata: ApplicationMetadata,
        origin: Option<String>,
        validation: WalletConnectionVerificationStatus,
    ) -> Result<GemSessionProposal, GemWalletConnectError> {
        let wallets = self.session.get_wallets().await?;
        let current_wallet_id = self.session.get_current_wallet_id()?;
        let required = rules::parse_chains(&required_chain_ids).ok_or(GemWalletConnectError::UnsupportedChains)?;
        let optional = rules::parse_known_chains(&optional_chain_ids);
        if required.is_empty() && optional.is_empty() && !optional_chain_ids.is_empty() {
            return Err(GemWalletConnectError::UnsupportedChains);
        }
        let verification_status = WalletConnectVerifier::validate_origin(metadata.url.clone(), origin, validation);
        if rules::is_origin_rejected(&verification_status) {
            return Err(GemWalletConnectError::InvalidOrigin);
        }
        let wallets = rules::session_wallets(wallets, &required, &optional);
        let default_wallet = rules::default_wallet(&wallets, current_wallet_id).ok_or(GemWalletConnectError::UnsupportedWallets)?;
        Ok(GemSessionProposal {
            proposal: WalletConnectionSessionProposal { default_wallet, wallets, metadata },
            verification_status,
        })
    }

    pub async fn prepare_authentication(
        &self,
        chain_ids: Vec<String>,
        domain: String,
        metadata: ApplicationMetadata,
        origin: Option<String>,
        validation: WalletConnectionVerificationStatus,
    ) -> Result<GemSessionProposal, GemWalletConnectError> {
        validate_domain(&domain, &metadata.url).map_err(|_| GemWalletConnectError::InvalidOrigin)?;
        self.prepare_session_proposal(vec![], rules::authentication_chain_ids(&chain_ids), metadata, origin, validation).await
    }

    pub fn connections_view(&self, connections: Vec<WalletConnection>) -> GemConnectionsView {
        let groups: Vec<GemGroup> = rules::connection_groups(connections)
            .into_iter()
            .map(|(wallet, connections)| {
                let items = connections.into_iter().map(|connection| GemListItem::Connection { connection: self.gem_connection(connection) }).collect();
                GemGroup::named(wallet.id.id(), wallet.name, items)
            })
            .collect();
        GemConnectionsView {
            list: GemGroupList {
                phase: GemListPhase::local(!groups.is_empty(), empty_state(GemEmptyStateKind::WalletConnect)),
                groups,
            },
            docs_url: DocsUrl::WalletConnect.url_for(self.platform),
        }
    }

    pub fn connection_details(&self, connection: WalletConnection) -> GemConnectionDetails {
        GemConnectionDetails {
            rows: rules::connection_detail_rows(&connection),
            connection: self.gem_connection(connection),
        }
    }
}

impl GemWalletConnectService {
    pub(crate) async fn add_connection(&self, connection: WalletConnection) -> Result<(), GemServiceError> {
        self.store.add_connection(connection).await
    }

    pub(crate) async fn update_sessions(&self, sessions: Vec<WalletConnectionSession>) -> Result<(), GemServiceError> {
        let local = self.store.get_sessions().await?;
        let delete_ids = rules::sessions_to_delete(&local, &sessions);
        if !delete_ids.is_empty() {
            self.store.delete_sessions(delete_ids).await?;
        }
        for session in rules::sessions_to_update(&local, sessions) {
            self.store.update_session(session).await?;
        }
        Ok(())
    }

    pub(crate) fn session_approval(&self, wallet: Wallet) -> GemSessionApproval {
        let chains = rules::session_chains(&wallet, &supported_chains());
        let accounts = wallet.accounts.into_iter().filter(|account| chains.contains(&account.chain)).collect();
        GemSessionApproval {
            chains,
            accounts,
            methods: rules::session_methods(),
            events: rules::session_events(),
        }
    }

    pub(crate) fn session(&self, topic: String, accounts: Vec<String>, expire_at: i64, metadata: ApplicationMetadata) -> WalletConnectionSession {
        rules::session(topic, rules::account_chains(&accounts), DateTime::from_timestamp(expire_at), metadata)
    }

    pub async fn config_session_properties(&self, properties: HashMap<String, String>, caip2_chains: Vec<String>, accounts: Vec<Account>) -> HashMap<String, String> {
        let chains = rules::parse_known_chains(&caip2_chains);
        let accounts = self.with_public_keys(accounts, &chains).await;
        config_session_properties(properties, &chains, &accounts)
    }

    pub fn authentication_accounts(&self, chain_ids: Vec<String>, wallet: Wallet) -> Vec<GemWalletConnectAuthAccount> {
        rules::authentication_accounts(&chain_ids, &wallet)
    }

    pub fn authentication_methods(&self) -> Vec<String> {
        rules::authentication_methods()
    }

    pub async fn delete_session(&self, session_id: String) -> Result<(), GemServiceError> {
        self.store.delete_sessions(vec![session_id]).await
    }

    pub async fn request_outcome(&self, request: GemWalletConnectSessionRequest) -> GemWalletConnectOutcome {
        if !self.should_process_message(rules::request_message_id(&request.topic, &request.request_id)) {
            return GemWalletConnectOutcome::Ignored;
        }
        let expiry = request.expiry;
        if rules::is_expired(expiry, DateTime::now()) {
            return GemWalletConnectOutcome::expired();
        }
        let Ok(connection) = self.connection(&request.topic).await else {
            return GemWalletConnectOutcome::rejected();
        };
        let domain = connection.session.metadata.url;
        if self.is_origin_rejected(domain.clone(), request.origin.clone(), request.validation.clone()) {
            return GemWalletConnectOutcome::failed(GemWalletConnectFailure::MaliciousOrigin);
        }
        let Some(chain_id) = request.chain_id.clone() else {
            return GemWalletConnectOutcome::rejected();
        };
        match self.request_response(&request, chain_id, domain).await {
            Ok(outcome) => outcome,
            Err(GemServiceError::Expired) => GemWalletConnectOutcome::expired(),
            Err(_) if rules::is_expired(expiry, DateTime::now()) => GemWalletConnectOutcome::expired(),
            Err(GemServiceError::Cancelled) => GemWalletConnectOutcome::rejected(),
            Err(error) => GemWalletConnectOutcome::failed(GemWalletConnectFailure::Failed { error: error.text() }),
        }
    }

    pub fn should_process_message(&self, message_id: String) -> bool {
        let mut seen = self.seen_messages.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        rules::record_seen_message(&mut seen, message_id, SEEN_MESSAGES_LIMIT)
    }

    fn is_origin_rejected(&self, metadata_url: String, origin: Option<String>, validation: WalletConnectionVerificationStatus) -> bool {
        rules::is_origin_rejected(&WalletConnectVerifier::validate_origin(metadata_url, origin, validation))
    }

    async fn request_response(&self, request: &GemWalletConnectSessionRequest, chain_id: String, domain: String) -> Result<GemWalletConnectOutcome, GemServiceError> {
        let action = WalletConnectRequestHandler::parse_request(WalletConnectRequest {
            topic: request.topic.clone(),
            method: request.method.clone(),
            params: request.params.clone(),
            chain_id: Some(chain_id),
            domain: domain.clone(),
        })
        .map_err(GemServiceError::core)?;
        let session_id = request.topic.clone();
        let response = match action {
            WalletConnectAction::SignMessage { chain, sign_type, data } => {
                let (connection, account) = self.connection_account(&session_id, chain).await?;
                validate_sign_message_account(&sign_type, &data, &account.address).map_err(|msg| GemServiceError::InvalidInput { msg })?;
                let message = decode_sign_message(chain, sign_type.clone(), data.clone());
                rules::reject_gem_auth_message(&message)?;
                let simulation = self.simulation.simulate_sign_message(chain, sign_type, data, domain.clone()).await?;
                let payload = scan_rules::sign_message_payload(chain, &account.address, &simulation, domain);
                let (assets, scan) = futures::join!(self.assets.ensure_simulation_assets(simulation.asset_ids()), self.scanner.scan(payload.clone()));
                let assets = assets?.into_iter().map(|basic| basic.asset).collect();
                let simulation = match scan_rules::sign_message_verdict(scan.as_ref(), &payload) {
                    SignMessageVerdict::MaliciousWebsite => return Ok(GemWalletConnectOutcome::failed(GemWalletConnectFailure::MaliciousOrigin)),
                    SignMessageVerdict::SuspiciousSpender => scan_rules::with_suspicious_spender(simulation),
                    SignMessageVerdict::Allowed => simulation,
                };
                self.ensure_live(request.expiry)?;
                self.session.set_current_wallet_id(Some(connection.wallet.id.clone()))?;
                let signature = self
                    .signer
                    .sign_message(GemWalletConnectMessageRequest {
                        session_id,
                        request_id: request.request_id.clone(),
                        chain,
                        wallet: connection.wallet,
                        account,
                        session: connection.session,
                        simulation,
                        message,
                        assets,
                    })
                    .await?;
                WalletConnectResponseHandler::encode_sign_message(chain.chain_type(), signature)
            }
            WalletConnectAction::SignTransaction { chain, transaction_type, data } => {
                let transaction_id = self.sign_transaction(request, chain, transaction_type, data, GemWalletConnectTransactionAction::Sign).await?;
                WalletConnectResponseHandler::encode_sign_transaction(chain.chain_type(), transaction_id)
            }
            WalletConnectAction::SignAllTransactions { chain, transaction_type, transactions } => {
                let (connection, account) = self.connection_account(&request.topic, chain).await?;
                let transactions = transactions
                    .into_iter()
                    .map(|data| Ok((self.read_transaction(&account, &transaction_type, &data)?, data)))
                    .collect::<Result<Vec<_>, GemServiceError>>()?;
                let mut signed = Vec::with_capacity(transactions.len());
                for (transaction, data) in transactions {
                    signed.push(
                        self.review_transaction(request, connection.clone(), account.clone(), transaction_type.clone(), data, transaction, GemWalletConnectTransactionAction::Sign)
                            .await?,
                    );
                }
                WalletConnectResponseHandler::encode_sign_all_transactions(signed)
            }
            WalletConnectAction::SendTransaction { chain, transaction_type, data } => {
                let transaction_id = self.sign_transaction(request, chain, transaction_type, data, GemWalletConnectTransactionAction::Send).await?;
                WalletConnectResponseHandler::encode_send_transaction(chain.chain_type(), transaction_id)
            }
            WalletConnectAction::GetAccounts { chain } => {
                let accounts = self.get_accounts(&session_id, chain).await?;
                WalletConnectResponseHandler::encode_get_accounts(chain.chain_type(), &accounts)
            }
            WalletConnectAction::ChainOperation { operation } => return self.chain_operation(&session_id, operation).await,
            WalletConnectAction::Unsupported { .. } => {
                return Ok(GemWalletConnectOutcome::respond_error(Reason::method_not_found()));
            }
        };
        Ok(GemWalletConnectOutcome::Respond {
            response: GemWalletConnectResponse::Response { value: response },
        })
    }

    async fn sign_transaction(&self, request: &GemWalletConnectSessionRequest, chain: Chain, transaction_type: WalletConnectTransactionType, data: String, action: GemWalletConnectTransactionAction) -> Result<String, GemServiceError> {
        let (connection, account) = self.connection_account(&request.topic, chain).await?;
        let transaction = self.read_transaction(&account, &transaction_type, &data)?;
        self.review_transaction(request, connection, account, transaction_type, data, transaction, action).await
    }

    fn read_transaction(&self, account: &Account, transaction_type: &WalletConnectTransactionType, data: &str) -> Result<WalletConnectTransaction, GemServiceError> {
        let transaction = WalletConnectRequestHandler::decode_send_transaction(account.chain, transaction_type.clone(), data.to_string()).map_err(GemServiceError::core)?;
        rules::validate_transaction_sender(&transaction, account)?;
        Ok(transaction)
    }

    async fn review_transaction(
        &self,
        request: &GemWalletConnectSessionRequest,
        connection: WalletConnection,
        account: Account,
        transaction_type: WalletConnectTransactionType,
        data: String,
        transaction: WalletConnectTransaction,
        action: GemWalletConnectTransactionAction,
    ) -> Result<String, GemServiceError> {
        let simulation = self.simulation.simulate_send_transaction(account.chain, transaction_type, data, &account.address).await?;
        let transfer = rules::transfer_data(connection.session.metadata.clone(), transaction, &account, action)?;
        self.ensure_live(request.expiry)?;
        self.session.set_current_wallet_id(Some(connection.wallet.id.clone()))?;
        self.signer
            .sign_transaction(GemWalletConnectTransactionRequest {
                session_id: request.topic.clone(),
                request_id: request.request_id.clone(),
                chain: account.chain,
                wallet: connection.wallet,
                account,
                session: connection.session,
                simulation,
                transfer,
                action,
            })
            .await
    }

    fn ensure_live(&self, expiry: Option<u64>) -> Result<(), GemServiceError> {
        match rules::is_expired(expiry, DateTime::now()) {
            true => Err(GemServiceError::Cancelled),
            false => Ok(()),
        }
    }

    async fn get_accounts(&self, session_id: &str, chain: Chain) -> Result<Vec<Account>, GemServiceError> {
        let connection = self.connection(session_id).await?;
        rules::validate_session_chain(&connection.session, chain)?;
        Ok(connection.wallet.accounts.into_iter().filter(|account| account.chain == chain).collect())
    }

    async fn connection_account(&self, session_id: &str, chain: Chain) -> Result<(WalletConnection, Account), GemServiceError> {
        let connection = self.connection(session_id).await?;
        let account = rules::session_account(&connection, chain)?;
        Ok((connection, account))
    }

    async fn chain_operation(&self, session_id: &str, operation: WalletConnectChainOperation) -> Result<GemWalletConnectOutcome, GemServiceError> {
        Ok(match operation {
            WalletConnectChainOperation::AddChain { chain_id } => rules::add_chain_outcome(&self.connection(session_id).await?, chain_id),
            WalletConnectChainOperation::SwitchChain { chain_id } => rules::switch_chain_outcome(&self.connection(session_id).await?, chain_id),
            WalletConnectChainOperation::GetChainId { chain_id } => rules::chain_id_outcome(chain_id),
        })
    }

    async fn connection(&self, session_id: &str) -> Result<WalletConnection, GemServiceError> {
        self.store.get_connection(session_id.to_string()).await?.ok_or_else(|| GemServiceError::NotFound {
            msg: format!("WalletConnect session {session_id} not found"),
        })
    }

    fn gem_connection(&self, connection: WalletConnection) -> GemConnection {
        GemConnection {
            row: application::connection_row(&connection.session.metadata),
            connection,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::TestWalletConnectSigner;
    use super::*;
    use crate::services::error_text::GemErrorText;
    use futures::executor::block_on;
    use gem_wallet_connect::WalletConnectResponseType;
    use num_bigint::BigUint;
    use primitives::testkit::signer_mock::TEST_PRIVATE_KEY_SOLANA_ADDRESS;
    use primitives::{ApprovalData, AssetId, SimulationPayloadValue, SimulationSeverity, SimulationWarning, SimulationWarningApproval, SimulationWarningType, WalletId};
    use std::time::Duration;

    #[test]
    fn test_the_connections_view_links_the_walletconnect_guide() {
        block_on(async {
            let service = GemWalletConnectService::mock(Ok(String::new()), Wallet::mock()).await;

            let view = service.connections_view(vec![]);

            assert!(view.list.groups.is_empty());
            assert_eq!(
                view.list.phase,
                GemListPhase::Empty {
                    state: empty_state(GemEmptyStateKind::WalletConnect)
                },
                "no connections shows the walletconnect empty state"
            );
            assert_eq!(view.docs_url, DocsUrl::WalletConnect.url_for(Platform::IOS));
        });
    }

    async fn prepare_session_proposal(service: &GemWalletConnectService, required: &[&str], optional: &[&str]) -> Result<GemSessionProposal, GemWalletConnectError> {
        let chain_ids = |chain_ids: &[&str]| chain_ids.iter().map(|chain_id| chain_id.to_string()).collect();
        let metadata = rules::application_metadata("dApp".to_string(), String::new(), "https://app.example.com".to_string(), vec![]);
        service
            .prepare_session_proposal(chain_ids(required), chain_ids(optional), metadata, Some("https://app.example.com".to_string()), WalletConnectionVerificationStatus::Verified)
            .await
    }

    #[test]
    fn test_prepare_session_proposal_refuses_chains_the_session_cannot_hold() {
        block_on(async {
            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Cosmos, Chain::Osmosis, Chain::Algorand]);
            let service = GemWalletConnectService::mock(Ok(String::new()), wallet.clone()).await;
            let unsupported = ["cosmos:cosmoshub-4", "cosmos:osmosis-1", "algorand:wGHE2Pwdvd7S12BL5FaOP20EGYesN73k", "solana:EtWTRABZaYq6iMfeYKouRu166VU2xqa1"];

            for chain_id in unsupported {
                assert_eq!(
                    prepare_session_proposal(&service, &[chain_id], &[]).await.err(),
                    Some(GemWalletConnectError::UnsupportedChains),
                    "a dApp requiring {chain_id} is refused before the connect sheet, as approval would refuse it"
                );
                assert_eq!(
                    prepare_session_proposal(&service, &[], &[chain_id]).await.err(),
                    Some(GemWalletConnectError::UnsupportedChains),
                    "sign-client sends every namespace as optional, so a dApp offering only {chain_id} is told its network is unsupported"
                );
            }
            assert_eq!(
                prepare_session_proposal(&service, &[], &["eip155:56"]).await.err(),
                Some(GemWalletConnectError::UnsupportedWallets),
                "a supported network the wallet has no account on is a missing wallet, not an unsupported network"
            );
            let prepared = prepare_session_proposal(&service, &["eip155:1"], &unsupported).await.unwrap();
            assert_eq!(prepared.proposal.default_wallet.id, wallet.id);
        });
    }

    #[test]
    fn test_switch_ethereum_chain_reads_the_session_from_the_store() {
        block_on(async {
            let service = GemWalletConnectService::mock(Ok(String::new()), Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Base])).await;
            service.store.update_session(WalletConnectionSession::mock("topic", &[Chain::Ethereum])).await.unwrap();
            let request = |request_id: &str, method: &str| GemWalletConnectSessionRequest {
                method: method.to_string(),
                params: r#"[{"chainId":"0x2105"}]"#.to_string(),
                ..GemWalletConnectSessionRequest::mock(request_id)
            };

            assert_eq!(
                service.request_outcome(request("1", "wallet_switchEthereumChain")).await,
                GemWalletConnectOutcome::AddSessionAccount { account: "eip155:8453:address".to_string() }
            );
            assert_eq!(service.request_outcome(request("2", "wallet_addEthereumChain")).await, GemWalletConnectOutcome::respond_null());
        });
    }

    #[test]
    fn test_process_tron_approval_request() {
        block_on(async {
            for (params, owner, spender, contract, value, is_unlimited) in [
                (
                    include_str!("../../../../crates/gem_wallet_connect/testdata/tron_send_transaction.json"),
                    "TJoSEwEqt7cT3TUwmEoUYnYs5cZR3xSukM",
                    "TJoSEwEqt7cT3TUwmEoUYnYs5cZR3xSukM",
                    "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t",
                    BigUint::from(0u32),
                    false,
                ),
                (
                    include_str!("../../../../crates/gem_tron/testdata/wallet_connect_permit2_approval.json"),
                    "TA7mCjHFfo68FG3wc6pDCeRGbJSPZkBfL7",
                    "TQqgNg13s2DjvXhW1ky4v6TsR8wZGvb7Y4",
                    "TTJxU3P8rHycAyFY4kVtGNfmnMH4ezcuM9",
                    BigUint::from_bytes_be(&[0xff; 20]),
                    true,
                ),
            ] {
                for (method, action) in [("tron_signTransaction", GemWalletConnectTransactionAction::Sign), ("tron_sendTransaction", GemWalletConnectTransactionAction::Send)] {
                    let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Tron, owner)]);
                    let signer = Arc::new(TestWalletConnectSigner::new(Ok("{}".to_string())));
                    let provider = crate::testkit::TestAlienProvider::with_json_by_path(200, &[("/wallet/getcontract", r#"{"origin_address":"TU3rMHyWHzeEJBReWLzHko728hbz6MtfNg"}"#)]);
                    let service = GemWalletConnectService::mock_with_signer(signer.clone(), wallet, Arc::new(provider)).await;
                    let outcome = service
                        .request_outcome(GemWalletConnectSessionRequest {
                            method: method.to_string(),
                            params: params.to_string(),
                            chain_id: Some("tron:0x2b6653dc".to_string()),
                            ..GemWalletConnectSessionRequest::mock(method)
                        })
                        .await;
                    let GemWalletConnectOutcome::Respond { .. } = outcome else { panic!("{outcome:?}") };
                    let requests = signer.transactions.lock().unwrap();
                    assert_eq!(requests.len(), 1);
                    let request = &requests[0];
                    assert_eq!(request.request_id, method, "the review knows which dapp request it answers");
                    assert_eq!(request.action, action);
                    assert_eq!(request.transfer.recipient.address, contract);
                    assert_eq!(
                        request.transfer.input_type.get_generic_data().unwrap().approval,
                        Some(ApprovalData {
                            token: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t".to_string(),
                            spender: spender.to_string(),
                            value: value.clone(),
                            is_unlimited,
                        })
                    );
                    assert_eq!(request.simulation.header.as_ref().unwrap().asset_id.to_string(), "tron_TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t");
                    assert_eq!(request.simulation.payload[0].value, SimulationPayloadValue::text("Approve"));
                    assert_eq!(request.simulation.payload[1].value, SimulationPayloadValue::address(contract));
                    assert_eq!(request.simulation.payload[2].value, SimulationPayloadValue::address(spender));
                    assert_eq!(request.simulation.header.as_ref().unwrap().is_unlimited, is_unlimited);
                    assert_eq!(request.simulation.warnings.len(), 1);
                }
            }
        });
    }

    #[test]
    fn test_process_siws_request() {
        let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Solana, TEST_PRIVATE_KEY_SOLANA_ADDRESS)]);
        let service = block_on(GemWalletConnectService::mock(Ok("signature".to_string()), wallet));
        assert_eq!(
            block_on(service.request_outcome(GemWalletConnectSessionRequest::mock_siws())),
            GemWalletConnectOutcome::Respond {
                response: GemWalletConnectResponse::Response {
                    value: WalletConnectResponseType::Object {
                        json: r#"{"signature":"signature"}"#.to_string()
                    },
                },
            }
        );
    }

    #[test]
    fn test_a_solana_batch_is_reviewed_and_signed_one_transaction_at_a_time() {
        block_on(async {
            let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../../crates/gem_wallet_connect/testdata/solana_sign_all_transactions.json")).unwrap();
            let transaction = fixture["transactions"][0].as_str().unwrap();
            let batch = |transactions: &[&str]| GemWalletConnectSessionRequest {
                method: "solana_signAllTransactions".to_string(),
                params: serde_json::json!({ "transactions": transactions }).to_string(),
                chain_id: Some("solana:5eykt4UsFv8P8NJdTREpY1vzqKqZKvdp".to_string()),
                ..GemWalletConnectSessionRequest::mock("batch")
            };
            let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Solana, TEST_PRIVATE_KEY_SOLANA_ADDRESS)]);
            let service_with = |result: Result<String, GemServiceError>| {
                let signer = Arc::new(TestWalletConnectSigner::new(result));
                (GemWalletConnectService::mock_with_signer(signer.clone(), wallet.clone(), Arc::new(crate::testkit::TestAlienProvider::with_status(200))), signer)
            };

            let (service, signer) = service_with(Ok("signed".to_string()));
            assert_eq!(
                service.await.request_outcome(batch(&[transaction, transaction])).await,
                GemWalletConnectOutcome::Respond {
                    response: GemWalletConnectResponse::Response {
                        value: WalletConnectResponseType::Object {
                            json: r#"{"transactions":["signed","signed"]}"#.to_string()
                        },
                    },
                }
            );
            assert_eq!(signer.transactions.lock().unwrap().len(), 2, "each transaction gets its own review");

            let (service, signer) = service_with(Err(GemServiceError::Cancelled));
            assert_eq!(service.await.request_outcome(batch(&[transaction, transaction])).await, GemWalletConnectOutcome::rejected());
            assert_eq!(signer.transactions.lock().unwrap().len(), 1, "a rejected review refuses the whole batch");

            let (service, signer) = service_with(Ok("signed".to_string()));
            let GemWalletConnectOutcome::Fail { .. } = service.await.request_outcome(batch(&[transaction, "not a transaction"])).await else {
                panic!("a batch with an unreadable transaction is refused");
            };
            assert!(signer.transactions.lock().unwrap().is_empty(), "nothing is reviewed before every transaction reads");
        });
    }

    #[test]
    fn test_process_siws_request_account_mismatch() {
        let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Solana, "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA")]);
        let service = block_on(GemWalletConnectService::mock(Err(GemServiceError::Platform { msg: "signer callback reached".to_string() }), wallet));
        assert_eq!(
            block_on(service.request_outcome(GemWalletConnectSessionRequest::mock_siws())),
            GemWalletConnectOutcome::failed(GemWalletConnectFailure::Failed {
                error: GemErrorText::message("SIWS address does not match signing account".to_string())
            })
        );
    }

    #[test]
    fn test_request_outcomes() {
        block_on(async {
            let service = GemWalletConnectService::mock(Ok("0xsignature".to_string()), Wallet::mock()).await;

            let signed = service.request_outcome(GemWalletConnectSessionRequest::mock("1")).await;
            assert_eq!(
                signed,
                GemWalletConnectOutcome::Respond {
                    response: GemWalletConnectResponse::Response {
                        value: WalletConnectResponseType::String { value: "0xsignature".to_string() },
                    },
                }
            );

            let duplicate = service.request_outcome(GemWalletConnectSessionRequest::mock("1")).await;
            assert_eq!(
                duplicate,
                GemWalletConnectOutcome::Ignored,
                "a redelivered request gets no second answer: the first one is still being decided or was already sent"
            );

            let expired = service
                .request_outcome(GemWalletConnectSessionRequest {
                    expiry: Some((DateTime::now() - Duration::from_secs(1)).timestamp() as u64),
                    ..GemWalletConnectSessionRequest::mock("expired")
                })
                .await;
            assert_eq!(expired, GemWalletConnectOutcome::expired(), "a request the dapp stopped waiting for is answered as expired and never reaches the signer");

            let live = service
                .request_outcome(GemWalletConnectSessionRequest {
                    expiry: Some((DateTime::now() + Duration::from_secs(300)).timestamp() as u64),
                    ..GemWalletConnectSessionRequest::mock("live")
                })
                .await;
            let GemWalletConnectOutcome::Respond { .. } = live else {
                panic!("a request still inside its expiry is answered normally: {live:?}")
            };

            let malicious = service
                .request_outcome(GemWalletConnectSessionRequest {
                    validation: WalletConnectionVerificationStatus::Malicious,
                    ..GemWalletConnectSessionRequest::mock("2")
                })
                .await;
            assert_eq!(malicious, GemWalletConnectOutcome::failed(GemWalletConnectFailure::MaliciousOrigin));

            let unknown_session = service
                .request_outcome(GemWalletConnectSessionRequest {
                    topic: "other".to_string(),
                    ..GemWalletConnectSessionRequest::mock("4")
                })
                .await;
            assert_eq!(unknown_session, GemWalletConnectOutcome::rejected());

            let no_chain = service
                .request_outcome(GemWalletConnectSessionRequest {
                    chain_id: None,
                    ..GemWalletConnectSessionRequest::mock("5")
                })
                .await;
            assert_eq!(no_chain, GemWalletConnectOutcome::rejected());

            let chain_id = service
                .request_outcome(GemWalletConnectSessionRequest {
                    method: "eth_chainId".to_string(),
                    chain_id: Some("eip155:42161".to_string()),
                    ..GemWalletConnectSessionRequest::mock("6")
                })
                .await;
            assert_eq!(
                chain_id,
                GemWalletConnectOutcome::Respond {
                    response: GemWalletConnectResponse::Response {
                        value: WalletConnectResponseType::String { value: "0xa4b1".to_string() }
                    }
                }
            );

            let cancelled = GemWalletConnectService::mock(Err(GemServiceError::Cancelled), Wallet::mock())
                .await
                .request_outcome(GemWalletConnectSessionRequest::mock("7"))
                .await;
            assert_eq!(cancelled, GemWalletConnectOutcome::rejected(), "the user's own cancel is not an error");

            let expired = GemWalletConnectService::mock(Err(GemServiceError::Expired), Wallet::mock())
                .await
                .request_outcome(GemWalletConnectSessionRequest::mock("9"))
                .await;
            assert_eq!(
                expired,
                GemWalletConnectOutcome::expired(),
                "a review closed by the SDK's expiry is answered as expired, even when the request carries no expiry"
            );

            let failed = GemWalletConnectService::mock(Err(GemServiceError::Platform { msg: "keystore".to_string() }), Wallet::mock())
                .await
                .request_outcome(GemWalletConnectSessionRequest::mock("8"))
                .await;
            assert_eq!(
                failed,
                GemWalletConnectOutcome::failed(GemWalletConnectFailure::Failed {
                    error: GemErrorText::message("keystore".to_string())
                })
            );
        });
    }

    fn permit2_request() -> GemWalletConnectSessionRequest {
        let typed_data = include_str!("../../../../crates/gem_evm/testdata/uniswap_permit2.json");
        GemWalletConnectSessionRequest {
            method: "eth_signTypedData_v4".to_string(),
            params: serde_json::to_string(&serde_json::json!(["address", typed_data])).unwrap(),
            ..GemWalletConnectSessionRequest::mock("permit2")
        }
    }

    async fn scanned_service(scan: Option<&str>) -> (GemWalletConnectService, Arc<testkit::TestWalletConnectSigner>, Arc<crate::testkit::TestAlienProvider>) {
        let signer = Arc::new(testkit::TestWalletConnectSigner::new(Ok("0xsignature".to_string())));
        let node = r#"{"jsonrpc":"2.0","id":1,"result":"0x6080"}"#;
        let provider = Arc::new(crate::testkit::TestAlienProvider::with_json_by_path(200, &[("transactions/scan", scan.unwrap_or("not json")), ("gemnodes.com", node)]));
        let service = GemWalletConnectService::mock_with_signer(signer.clone(), Wallet::mock(), provider.clone()).await;
        (service, signer, provider)
    }

    #[test]
    fn test_a_request_makes_its_wallet_current_and_leaves_it_current() {
        let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Solana, TEST_PRIVATE_KEY_SOLANA_ADDRESS)]);
        let other = WalletId::Multicoin("0xother".to_string());
        let service = block_on(GemWalletConnectService::mock(Ok("signature".to_string()), wallet.clone()));
        service.session.set_current_wallet_id(Some(other)).unwrap();

        let outcome = block_on(service.request_outcome(GemWalletConnectSessionRequest::mock_siws()));

        let GemWalletConnectOutcome::Respond { .. } = outcome else { panic!("{outcome:?}") };
        assert_eq!(service.session.get_current_wallet_id().unwrap(), Some(wallet.id));
    }

    #[test]
    fn test_a_request_rejected_before_the_signer_keeps_the_current_wallet() {
        block_on(async {
            let (service, _, _) = scanned_service(Some(r#"{"isScanComplete":true,"maliciousWebsite":"https://example.com"}"#)).await;
            let other = WalletId::Multicoin("0xother".to_string());
            service.session.set_current_wallet_id(Some(other.clone())).unwrap();

            service.request_outcome(GemWalletConnectSessionRequest::mock("phishing")).await;

            assert_eq!(service.session.get_current_wallet_id().unwrap(), Some(other));
        })
    }

    #[test]
    fn test_a_malicious_website_rejects_the_signature_before_the_signer() {
        block_on(async {
            let (service, signer, _) = scanned_service(Some(r#"{"isScanComplete":true,"maliciousWebsite":"https://example.com"}"#)).await;

            let outcome = service.request_outcome(GemWalletConnectSessionRequest::mock("phishing")).await;

            assert_eq!(outcome, GemWalletConnectOutcome::failed(GemWalletConnectFailure::MaliciousOrigin));
            assert!(signer.messages.lock().unwrap().is_empty());
        })
    }

    #[test]
    fn test_a_flagged_permit_spender_reaches_the_signer_with_a_critical_warning() {
        block_on(async {
            let spender = "0x3fC91A3afd70395Cd496C647d5a6CC9D4B2b7FAD";
            let body = format!(r#"{{"isScanComplete":true,"maliciousAddresses":[{{"chain":"ethereum","address":"{spender}"}}]}}"#);
            let (service, signer, provider) = scanned_service(Some(&body)).await;

            service.request_outcome(permit2_request()).await;

            let messages = signer.messages.lock().unwrap();
            let warning = &messages[0].simulation.warnings[0];
            assert_eq!(warning.warning, primitives::SimulationWarningType::SuspiciousSpender);
            assert!(messages[0].simulation.has_critical_warning());
            assert_eq!(provider.requested_paths().iter().filter(|path| path.contains("transactions/scan")).count(), 1);
        })
    }

    #[test]
    fn test_a_message_review_knows_which_dapp_request_it_answers() {
        block_on(async {
            let (service, signer, _) = scanned_service(None).await;

            service.request_outcome(permit2_request()).await;

            assert_eq!(signer.messages.lock().unwrap()[0].request_id, "permit2");
        })
    }

    #[test]
    fn test_a_failing_scan_signs_with_the_simulation_unchanged() {
        block_on(async {
            let (service, signer, _) = scanned_service(None).await;

            service.request_outcome(permit2_request()).await;

            let messages = signer.messages.lock().unwrap();
            assert_eq!(
                messages[0].simulation.warnings,
                vec![SimulationWarning {
                    severity: SimulationSeverity::Warning,
                    warning: SimulationWarningType::PermitApproval(SimulationWarningApproval {
                        asset_id: AssetId::from_token(Chain::Ethereum, "0xdAC17F958D2ee523a2206206994597C13D831ec7"),
                        value: None,
                    }),
                    message: None,
                }]
            );
        })
    }

    #[test]
    fn test_a_one_click_sign_in_must_name_the_app_it_comes_from() {
        block_on(async {
            let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Ethereum, "0x1111111111111111111111111111111111111111")]);
            let service = GemWalletConnectService::mock(Ok("0xsignature".to_string()), wallet).await;
            let prepare = |domain: &str| {
                service.prepare_authentication(
                    vec!["eip155:1".to_string()],
                    domain.to_string(),
                    ApplicationMetadata::mock(),
                    Some("https://example.com".to_string()),
                    WalletConnectionVerificationStatus::Verified,
                )
            };

            assert_eq!(prepare("app.uniswap.org").await.err(), Some(GemWalletConnectError::InvalidOrigin), "a login for another site is refused");
            assert_eq!(prepare("").await.err(), Some(GemWalletConnectError::InvalidOrigin));
            for domain in ["https://example.com/login", "app.uniswap.org@example.com", "app.uniswap.org wants you to sign in with your Ethereum account:\n@example.com"] {
                assert_eq!(
                    prepare(domain).await.err(),
                    Some(GemWalletConnectError::InvalidOrigin),
                    "the message opens with the domain as written, so only a host names the app: {domain}"
                );
            }
            assert_eq!(prepare("example.com").await.unwrap().verification_status, WalletConnectionVerificationStatus::Verified);
            assert_eq!(prepare("EXAMPLE.com:8443").await.unwrap().verification_status, WalletConnectionVerificationStatus::Verified);
        })
    }
}
