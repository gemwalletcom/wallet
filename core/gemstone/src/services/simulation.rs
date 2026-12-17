use std::collections::HashSet;
use std::sync::Arc;

use ::simulation::evm::SimulationClient;
use chain_traits::ChainSimulation;
use gem_evm::jsonrpc::TransactionObject;
use gem_evm::rpc::{EthereumClient, EthereumProvider};
use gem_jsonrpc::grpc::AlienGrpcTransport;
use gem_solana::rpc::{SolanaClient, SolanaProvider};
use gem_sui::rpc::{SuiClient, SuiProvider};
use gem_ton::rpc::client::TonClient;
use gem_tron::rpc::{TronProvider, client::TronClient};
use gem_wallet_connect::WCEthereumTransaction;
use gem_wallet_connect::{EvmTransactionKind, SignDigestType, WalletConnectTransactionType};
use primitives::{
    AddressName, AssetBasic, BlockExplorerLink, Chain, ChainAddress, EVMChain, SimulationBalanceChange, SimulationInput, SimulationPayloadField, SimulationPayloadFieldKind, SimulationPayloadValue, SimulationResult, SimulationSeverity,
    SimulationWarning, SimulationWarningType, TransactionType, ValueAccess, VerificationStatus,
};

use crate::address_formatter::name_text;
use crate::duration_formatter::countdown_parts;
use crate::formatted_number::GemValueTone;
use crate::models::copy::{GemCopy, address_copy};
use crate::models::custom_types::GemBigInt;
use crate::models::list::{GemListFieldValue, GemListRow, GemListRowTitle, GemNoticeKind, GemRowMenuItem, asset_status_notice, suspicious_address_title};
use crate::services::assets::rules::verification_status;
use crate::services::localization::GemLocalizedText;
use crate::{
    GemstoneError,
    alien::{AlienClient, AlienProvider, AlienProviderWrapper, coalescing_provider, new_alien_client},
    network::JsonRpcClient,
    services::{node::GemNodeService, wallet_connect::simulation},
};

#[derive(uniffi::Object)]
pub struct GemSimulationService {
    provider: Arc<dyn AlienProvider>,
    nodes: Arc<GemNodeService>,
}

#[uniffi::export]
impl GemSimulationService {
    #[uniffi::constructor]
    pub fn new(provider: Arc<dyn AlienProvider>, nodes: Arc<GemNodeService>) -> Self {
        Self {
            provider: coalescing_provider(provider),
            nodes,
        }
    }
}

impl GemSimulationService {
    pub async fn simulate_sign_message(&self, chain: Chain, sign_type: SignDigestType, data: String, session_domain: String) -> Result<SimulationResult, GemstoneError> {
        let validation_warnings = simulation::sign_message_validation_warnings(chain, &sign_type, &data, &session_domain);

        let simulation = match sign_type {
            SignDigestType::Eip712 => match simulation::parse_eip712_message(&data) {
                Some(message) => self.simulate_eip712_message(chain, &message).await?,
                None => SimulationResult::default(),
            },
            _ => SimulationResult::default(),
        };

        Ok(simulation.prepend_warnings(validation_warnings))
    }

    pub async fn simulate_send_transaction(&self, chain: Chain, transaction_type: WalletConnectTransactionType, data: String, signer_address: &str) -> Result<SimulationResult, GemstoneError> {
        let validation_warnings = simulation::send_transaction_validation_warnings(&transaction_type, &data, signer_address);

        let session_input = || SimulationInput {
            encoded_transaction: data.clone(),
            signer_address: Some(signer_address.to_string()),
        };

        let simulation = match &transaction_type {
            WalletConnectTransactionType::Ethereum => self.simulate_ethereum_transaction(chain, &data).await,
            WalletConnectTransactionType::Solana { .. } => self.simulate_params_transaction(Chain::Solana, &data, signer_address).await,
            WalletConnectTransactionType::Sui { .. } => self.simulate_params_transaction(Chain::Sui, &data, signer_address).await,
            WalletConnectTransactionType::Ton { .. } => self.simulate_chain_transaction(Chain::Ton, session_input()).await,
            WalletConnectTransactionType::Tron { .. } => self.simulate_chain_transaction(Chain::Tron, session_input()).await,
        }
        .unwrap_or_default();

        Ok(simulation.prepend_warnings(validation_warnings))
    }

    pub async fn simulate_transaction(&self, chain: Chain, encoded_transaction: String, signer_address: Option<String>) -> Result<SimulationResult, GemstoneError> {
        self.simulate_chain_transaction(chain, SimulationInput { encoded_transaction, signer_address }).await
    }
}

impl GemSimulationService {
    async fn simulate_eip712_message(&self, chain: Chain, message: &gem_evm::eip712::EIP712Message) -> Result<SimulationResult, GemstoneError> {
        let provider = self.ethereum_provider(chain)?;
        Ok(SimulationClient::new(&provider).simulate_eip712_message(chain, message).await?)
    }

    async fn simulate_ethereum_transaction(&self, chain: Chain, data: &str) -> Result<SimulationResult, GemstoneError> {
        let (transaction, kind) = simulation::decode_ethereum_transaction(chain, data)?;
        let calldata = simulation::decode_ethereum_calldata(&transaction)?;
        let provider = self.ethereum_provider(chain)?;

        match kind {
            EvmTransactionKind::TokenApproval(_) => Ok(SimulationClient::new(&provider).simulate_evm_calldata(chain, &calldata, &transaction.to).await?),
            EvmTransactionKind::Transfer | EvmTransactionKind::ContractCall => {
                let (calldata_result, balance_result) = self.simulate_calldata_and_balance_changes(chain, &calldata, &provider, &transaction).await;
                Ok(contract_call_result(calldata_result?, balance_result.unwrap_or_default()))
            }
        }
    }

    async fn simulate_calldata_and_balance_changes(
        &self,
        chain: Chain,
        calldata: &[u8],
        provider: &EthereumProvider<AlienClient>,
        transaction: &WCEthereumTransaction,
    ) -> (Result<SimulationResult, GemstoneError>, Result<SimulationResult, GemstoneError>) {
        let calldata_task = async {
            if calldata.is_empty() {
                Ok(SimulationResult::default())
            } else {
                SimulationClient::new(provider).simulate_evm_calldata(chain, calldata, &transaction.to).await.map_err(GemstoneError::from)
            }
        };
        futures::join!(calldata_task, self.simulate_ethereum_balance_changes(provider, transaction))
    }

    async fn simulate_ethereum_balance_changes(&self, provider: &EthereumProvider<AlienClient>, transaction: &WCEthereumTransaction) -> Result<SimulationResult, GemstoneError> {
        let encoded_transaction = serde_json::to_string(&map_transaction_object(transaction)).map_err(|error| error.to_string())?;

        Ok(provider.simulate_transaction(SimulationInput::new(encoded_transaction)).await?)
    }

    async fn simulate_params_transaction(&self, chain: Chain, data: &str, signer_address: &str) -> Result<SimulationResult, GemstoneError> {
        let params: serde_json::Value = serde_json::from_str(data).map_err(|error| error.to_string())?;
        let input = SimulationInput {
            encoded_transaction: params.get_value("transaction")?.string()?.to_string(),
            signer_address: Some(signer_address.to_string()),
        };
        self.simulate_chain_transaction(chain, input).await
    }

    async fn simulate_chain_transaction(&self, chain: Chain, input: SimulationInput) -> Result<SimulationResult, GemstoneError> {
        let provider = self.chain_simulation(chain)?;
        let grants_authority = provider.grants_authority(&input.encoded_transaction);
        let simulation = provider.simulate_transaction(input).await;
        if grants_authority && !simulation.as_ref().is_ok_and(SimulationResult::is_verified) {
            return Ok(SimulationResult::new(vec![SimulationWarning::account_control_change()], vec![]));
        }
        Ok(simulation?)
    }

    fn ethereum_provider(&self, chain: Chain) -> Result<EthereumProvider<AlienClient>, GemstoneError> {
        let chain = EVMChain::from_chain(chain).ok_or_else(|| format!("{chain} is not an EVM chain"))?;
        let url = self.nodes.node_url(chain.to_chain());
        let client = new_alien_client(url, self.provider.clone());
        Ok(EthereumProvider::new_rpc_only(EthereumClient::new(JsonRpcClient::new(client), chain)))
    }

    fn chain_simulation(&self, chain: Chain) -> Result<Box<dyn ChainSimulation>, GemstoneError> {
        let url = self.nodes.node_url(chain);
        let new_client = || new_alien_client(url.clone(), self.provider.clone());
        match chain {
            Chain::Solana => Ok(Box::new(SolanaProvider::new(SolanaClient::new(JsonRpcClient::new(new_client()))))),
            Chain::Sui => {
                let transport = AlienGrpcTransport::new(Arc::new(AlienProviderWrapper::new(self.provider.clone())));
                Ok(Box::new(SuiProvider::new_rpc_only(SuiClient::new_with_transport(url, Arc::new(transport)))))
            }
            Chain::Ton => Ok(Box::new(TonClient::new(new_client()))),
            Chain::Tron => Ok(Box::new(TronProvider::new_rpc_only(TronClient::new(new_client())))),
            _ => Err(format!("{chain} does not support transaction simulation").into()),
        }
    }
}

fn contract_call_result(calldata: SimulationResult, balances: SimulationResult) -> SimulationResult {
    SimulationResult {
        header: None,
        balance_changes: balances.balance_changes,
        ..calldata
    }
    .prepend_warnings(balances.warnings)
}

fn map_transaction_object(transaction: &WCEthereumTransaction) -> TransactionObject {
    TransactionObject {
        from: Some(transaction.from.clone()),
        to: transaction.to.clone(),
        gas: transaction.gas.clone().or_else(|| transaction.gas_limit.clone()),
        gas_price: None,
        max_fee_per_gas: None,
        max_priority_fee_per_gas: None,
        value: transaction.value.as_ref().map(|value| format!("{value:#x}")),
        data: transaction.data.clone().unwrap_or_default(),
    }
}

pub(crate) fn payload_fields(payload: Vec<SimulationPayloadField>, shows_header: bool) -> Vec<SimulationPayloadField> {
    if !shows_header {
        return payload;
    }
    payload.into_iter().filter(|field| field.kind != SimulationPayloadFieldKind::Value && field.kind != SimulationPayloadFieldKind::Token).collect()
}

pub fn payload_rows(fields: &[SimulationPayloadField], chain: Chain, address_url: impl Fn(Chain, String) -> BlockExplorerLink) -> Vec<GemListRow> {
    fields.iter().map(|field| payload_row(field, chain, &address_url)).collect()
}

pub fn named_payload_rows(rows: Vec<GemListRow>, names: &[AddressName]) -> Vec<GemListRow> {
    rows.into_iter()
        .map(|row| match row {
            GemListRow::Field {
                title,
                value: GemListFieldValue::Address { copy, explorer, .. },
            } => GemListRow::Field {
                title,
                value: address_value(copy, names, explorer),
            },
            row => row,
        })
        .collect()
}

pub fn address_requests(rows: &[GemListRow], chain: Chain) -> Vec<ChainAddress> {
    rows.iter()
        .filter_map(|row| match row {
            GemListRow::Field {
                value: GemListFieldValue::Address { copy, .. },
                ..
            } => Some(ChainAddress::new(chain, copy.value.clone())),
            _ => None,
        })
        .collect()
}

fn payload_row(field: &SimulationPayloadField, chain: Chain, address_url: impl Fn(Chain, String) -> BlockExplorerLink) -> GemListRow {
    let field_row = |value| GemListRow::Field { title: payload_title(field), value };
    match &field.value {
        SimulationPayloadValue::Text(text) => field_row(GemListFieldValue::Text { text: text.clone() }),
        SimulationPayloadValue::Address(address) => field_row(address_value(address_copy(chain, address.clone()), &[], address_url(chain, address.clone()))),
        SimulationPayloadValue::Timestamp(date) => field_row(GemListFieldValue::Date { date: *date }),
        SimulationPayloadValue::Duration(duration) => GemListRow::Duration {
            title: GemListRowTitle::LockTime,
            parts: countdown_parts(duration.as_secs() as i64),
            info: None,
            estimate: false,
        },
        SimulationPayloadValue::Resource(resource) => GemListRow::Label {
            title: GemListRowTitle::Resource,
            text: GemLocalizedText::Resource { resource: *resource },
            tone: GemValueTone::Plain,
            info: None,
            progress: false,
        },
        SimulationPayloadValue::Action(transaction_type) => match stake_action_title(transaction_type.clone()) {
            Some(title) => GemListRow::Label {
                title: GemListRowTitle::Method,
                text: GemLocalizedText::RowTitle { title },
                tone: GemValueTone::Plain,
                info: None,
                progress: false,
            },
            None => field_row(GemListFieldValue::Text { text: transaction_type.as_ref().to_string() }),
        },
    }
}

fn stake_action_title(transaction_type: TransactionType) -> Option<GemListRowTitle> {
    match transaction_type {
        TransactionType::StakeDelegate => Some(GemListRowTitle::Stake),
        TransactionType::StakeFreeze => Some(GemListRowTitle::Freeze),
        TransactionType::StakeUnfreeze => Some(GemListRowTitle::Unfreeze),
        TransactionType::StakeRewards => Some(GemListRowTitle::ClaimRewards),
        TransactionType::StakeWithdraw => Some(GemListRowTitle::Withdraw),
        TransactionType::Transfer
        | TransactionType::TransferNFT
        | TransactionType::Swap
        | TransactionType::TokenApproval
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRedelegate
        | TransactionType::AssetActivation
        | TransactionType::SmartContractCall
        | TransactionType::PerpetualOpenPosition
        | TransactionType::PerpetualClosePosition
        | TransactionType::PerpetualModifyPosition
        | TransactionType::EarnDeposit
        | TransactionType::EarnWithdraw => None,
    }
}

fn payload_title(field: &SimulationPayloadField) -> GemLocalizedText {
    let title = match field.kind {
        SimulationPayloadFieldKind::Contract => GemListRowTitle::Contract,
        SimulationPayloadFieldKind::Method | SimulationPayloadFieldKind::Action => GemListRowTitle::Method,
        SimulationPayloadFieldKind::Token => GemListRowTitle::Token,
        SimulationPayloadFieldKind::Spender => GemListRowTitle::Spender,
        SimulationPayloadFieldKind::Value => GemListRowTitle::Value,
        SimulationPayloadFieldKind::Expiration => GemListRowTitle::Expiration,
        SimulationPayloadFieldKind::Recipient => GemListRowTitle::Recipient,
        SimulationPayloadFieldKind::Validator => GemListRowTitle::Validator,
        SimulationPayloadFieldKind::Resource => GemListRowTitle::Resource,
        SimulationPayloadFieldKind::LockTime => GemListRowTitle::LockTime,
        SimulationPayloadFieldKind::Custom => {
            return GemLocalizedText::Text {
                text: field.label.clone().unwrap_or_default(),
            };
        }
    };
    GemLocalizedText::RowTitle { title }
}

fn address_value(copy: GemCopy, names: &[AddressName], explorer: BlockExplorerLink) -> GemListFieldValue {
    let name = names
        .iter()
        .find(|name| name.address.eq_ignore_ascii_case(&copy.value) && !name.name.eq_ignore_ascii_case(&copy.value))
        .map(|name| name.name.clone());
    GemListFieldValue::Address {
        text: name_text(name, copy.display.clone(), false).unwrap_or_else(|| copy.display.clone()),
        menu: vec![GemRowMenuItem::Copy { copy: copy.clone() }, GemRowMenuItem::view_on(&explorer)],
        copy,
        explorer,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WarningKind {
    UnlimitedApproval,
    NftCollectionApproval,
    ExternallyOwnedSpender,
    SuspiciousSpender,
    AccountControlChange,
    ValidationError,
}

impl WarningKind {
    fn title(self, severity: SimulationSeverity) -> GemListRowTitle {
        match self {
            Self::UnlimitedApproval => GemListRowTitle::UnlimitedApproval,
            Self::NftCollectionApproval => GemListRowTitle::NftCollectionApproval,
            Self::ExternallyOwnedSpender => GemListRowTitle::Warning,
            Self::SuspiciousSpender => suspicious_address_title(notice_kind(severity)),
            Self::AccountControlChange => GemListRowTitle::AccountControlChange,
            Self::ValidationError => match severity {
                SimulationSeverity::Critical => GemListRowTitle::Error,
                SimulationSeverity::Low | SimulationSeverity::Warning => GemListRowTitle::Warning,
            },
        }
    }

    fn default_message(self, severity: SimulationSeverity) -> Option<GemLocalizedText> {
        match self {
            Self::UnlimitedApproval => Some(GemLocalizedText::UnlimitedApprovalWarning),
            Self::ExternallyOwnedSpender => Some(GemLocalizedText::ExternallyOwnedSpenderWarning),
            Self::SuspiciousSpender => Some(GemLocalizedText::SuspiciousAddressDescription),
            Self::AccountControlChange => Some(GemLocalizedText::AccountControlChangeDescription),
            Self::NftCollectionApproval => None,
            Self::ValidationError => match severity {
                SimulationSeverity::Critical => Some(GemLocalizedText::ErrorOccurred),
                SimulationSeverity::Low | SimulationSeverity::Warning => None,
            },
        }
    }
}

fn notice_kind(severity: SimulationSeverity) -> GemNoticeKind {
    match severity {
        SimulationSeverity::Critical => GemNoticeKind::Error,
        SimulationSeverity::Low | SimulationSeverity::Warning => GemNoticeKind::Warning,
    }
}

pub fn warning_rows(warnings: &[SimulationWarning]) -> Vec<GemListRow> {
    warnings
        .iter()
        .filter_map(|warning| {
            let kind = match &warning.warning {
                SimulationWarningType::TokenApproval(approval) | SimulationWarningType::PermitApproval(approval) => approval.value.is_none().then_some(WarningKind::UnlimitedApproval),
                SimulationWarningType::PermitBatchApproval(value) => value.is_none().then_some(WarningKind::UnlimitedApproval),
                SimulationWarningType::NftCollectionApproval(_) => Some(WarningKind::NftCollectionApproval),
                SimulationWarningType::ExternallyOwnedSpender => Some(WarningKind::ExternallyOwnedSpender),
                SimulationWarningType::SuspiciousSpender => Some(WarningKind::SuspiciousSpender),
                SimulationWarningType::AccountControlChange => Some(WarningKind::AccountControlChange),
                SimulationWarningType::ValidationError => Some(WarningKind::ValidationError),
            }?;
            Some(GemListRow::Notice {
                title: kind.title(warning.severity),
                message: warning.message.clone().map(|text| GemLocalizedText::Text { text }).or_else(|| kind.default_message(warning.severity)),
                kind: notice_kind(warning.severity),
                info: None,
            })
        })
        .collect()
}

pub fn asset_status_rows(changes: &[SimulationBalanceChange], assets: &[AssetBasic]) -> Vec<GemListRow> {
    let statuses: HashSet<VerificationStatus> = changes
        .iter()
        .filter(|change| change.value > GemBigInt::ZERO)
        .filter_map(|change| assets.iter().find(|basic| basic.asset.id == change.asset_id))
        .filter_map(|basic| verification_status(&basic.asset, basic.score.rank))
        .collect();
    [VerificationStatus::Suspicious, VerificationStatus::Unverified]
        .into_iter()
        .find(|status| statuses.contains(status))
        .and_then(asset_status_notice)
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duration_formatter::{GemDurationPart, GemDurationUnit};
    use crate::services::assets::rules::default_asset_basic;
    use crate::services::node::GemNodeService;
    use crate::testkit::{TestAlienProvider, mock_wc_ethereum_transaction};
    use gem_encoding::encode_base64;
    use gem_solana::{AccountMeta, Instruction, Pubkey, TransactionBuilder, instructions::program_ids::token_program};
    use num_bigint::BigInt;
    use primitives::testkit::signer_mock::{TEST_EVM_SENDER, TEST_SOLANA_SENDER};
    use primitives::{AddressType, Asset, AssetId, AssetProperties, AssetScore, AssetType, SimulationPayloadFieldDisplay, SimulationWarningApproval};
    use primitives::{DateTime, Resource};
    use std::time::Duration;

    const CONTRACT_CODE_RESPONSE: &str = r#"{"jsonrpc":"2.0","id":1,"result":"0x1234"}"#;

    #[test]
    fn test_warning_rows_hide_bounded_approvals_and_keep_every_other_warning() {
        let rows = warning_rows(&[
            SimulationWarning::mock(SimulationWarningType::TokenApproval(SimulationWarningApproval::mock(Some(BigInt::from(1))))),
            SimulationWarning::mock(SimulationWarningType::PermitApproval(SimulationWarningApproval::mock(Some(BigInt::from(1))))),
            SimulationWarning::mock(SimulationWarningType::PermitBatchApproval(Some(BigInt::from(1)))),
            SimulationWarning::mock(SimulationWarningType::TokenApproval(SimulationWarningApproval::mock(None))),
            SimulationWarning::mock(SimulationWarningType::PermitApproval(SimulationWarningApproval::mock(None))),
            SimulationWarning::mock(SimulationWarningType::PermitBatchApproval(None)),
            SimulationWarning::mock(SimulationWarningType::NftCollectionApproval(AssetId::from_chain(Chain::Ethereum))),
            SimulationWarning::mock(SimulationWarningType::ExternallyOwnedSpender),
            SimulationWarning::new(SimulationSeverity::Critical, SimulationWarningType::SuspiciousSpender, None),
            SimulationWarning::account_control_change(),
            SimulationWarning::validation_error("Chain ID mismatch"),
        ]);
        let notice = |title: GemListRowTitle, message: Option<GemLocalizedText>| GemListRow::Notice {
            title,
            message,
            kind: GemNoticeKind::Warning,
            info: None,
        };
        let unlimited = notice(GemListRowTitle::UnlimitedApproval, Some(GemLocalizedText::UnlimitedApprovalWarning));

        assert_eq!(
            rows,
            vec![
                unlimited.clone(),
                unlimited.clone(),
                unlimited,
                notice(GemListRowTitle::NftCollectionApproval, None),
                notice(GemListRowTitle::Warning, Some(GemLocalizedText::ExternallyOwnedSpenderWarning)),
                GemListRow::Notice {
                    title: GemListRowTitle::SuspiciousAddress,
                    message: Some(GemLocalizedText::SuspiciousAddressDescription),
                    kind: GemNoticeKind::Error,
                    info: None,
                },
                GemListRow::Notice {
                    title: GemListRowTitle::AccountControlChange,
                    message: Some(GemLocalizedText::AccountControlChangeDescription),
                    kind: GemNoticeKind::Error,
                    info: None,
                },
                GemListRow::Notice {
                    title: GemListRowTitle::Error,
                    message: Some(GemLocalizedText::Text { text: "Chain ID mismatch".to_string() }),
                    kind: GemNoticeKind::Error,
                    info: None,
                },
            ]
        );
    }

    #[test]
    fn test_a_warning_without_its_own_message_reads_the_kind_default() {
        let critical = SimulationWarning {
            message: None,
            ..SimulationWarning::validation_error("")
        };
        assert_eq!(
            warning_rows(&[critical]),
            vec![GemListRow::Notice {
                title: GemListRowTitle::Error,
                message: Some(GemLocalizedText::ErrorOccurred),
                kind: GemNoticeKind::Error,
                info: None,
            }]
        );
        let low = SimulationWarning {
            message: None,
            severity: SimulationSeverity::Warning,
            ..SimulationWarning::validation_error("")
        };
        assert_eq!(
            warning_rows(&[low]),
            vec![GemListRow::Notice {
                title: GemListRowTitle::Warning,
                message: None,
                kind: GemNoticeKind::Warning,
                info: None,
            }]
        );
    }

    #[test]
    fn test_a_contract_call_is_not_headlined_by_the_approval_in_its_calldata() {
        let approval = SimulationResult {
            header: Some(primitives::SimulationHeader {
                asset_id: AssetId::new("ethereum_0xdac17f958d2ee523a2206206994597c13d831ec7").unwrap(),
                value: None,
                is_unlimited: true,
            }),
            ..SimulationResult::default()
        };
        let sent = SimulationResult {
            balance_changes: vec![SimulationBalanceChange::mock(AssetId::new("ethereum").unwrap(), BigInt::from(-1000), 18)],
            ..SimulationResult::default()
        };

        let result = contract_call_result(approval, sent.clone());

        assert_eq!(result.header, None, "an approval that also sends coins leads with the coins, not the approval");
        assert_eq!(result.balance_changes, sent.balance_changes);
    }

    #[test]
    fn test_asset_status_rows_flag_incoming_tokens_gem_has_not_verified() {
        let token = |token_id: &str, symbol: &str| Asset::new(AssetId::from_token(Chain::Solana, token_id), symbol.to_string(), symbol.to_string(), 6, AssetType::SPL);
        let fake = token("FakeMint1111111111111111111111111111111111111", "USDC");
        let other_fake = token("FakeMint2222222222222222222222222222222222222", "USDT");
        let spam = token("SpamMint1111111111111111111111111111111111111", "SPAM");
        let outgoing = token("OutMint11111111111111111111111111111111111111", "OUT");
        let usdc = primitives::known_assets::SOLANA_USDC.clone();
        let sol = Asset::from_chain(Chain::Solana);
        let assets = vec![
            default_asset_basic(fake.clone()),
            default_asset_basic(other_fake.clone()),
            AssetBasic::new(spam.clone(), AssetProperties::default(spam.id.clone()), AssetScore::new(1)),
            default_asset_basic(outgoing.clone()),
            AssetBasic::new(usdc.clone(), AssetProperties::default(usdc.id.clone()), AssetScore::new(34)),
            AssetBasic::new(sol.clone(), AssetProperties::default(sol.id.clone()), AssetScore::new(0)),
        ];
        let change = |asset: &Asset, value: i64| SimulationBalanceChange::mock(asset.id.clone(), BigInt::from(value), 6);
        let notice = |status| asset_status_notice(status).unwrap();

        assert_eq!(asset_status_rows(&[change(&usdc, 10), change(&sol, 1), change(&outgoing, -5)], &assets), vec![]);
        assert_eq!(asset_status_rows(&[change(&usdc, -10), change(&fake, 10), change(&other_fake, 10)], &assets), vec![notice(VerificationStatus::Unverified)]);
        assert_eq!(asset_status_rows(&[change(&fake, 10), change(&spam, 1)], &assets), vec![notice(VerificationStatus::Suspicious)], "the worst status wins");
    }

    #[test]
    fn test_map_transaction_object_normalizes_empty_calldata_to_0x() {
        let transaction_object = map_transaction_object(&mock_wc_ethereum_transaction());

        assert_eq!(serde_json::to_value(transaction_object).unwrap()["data"], "0x");
    }

    #[test]
    fn test_map_transaction_object_passes_gas_limit_and_omits_fee_prices() {
        let transaction = WCEthereumTransaction {
            gas_limit: Some("0x5208".to_string()),
            gas_price: Some("0x9502f900".to_string()),
            max_fee_per_gas: Some("0x59682f10".to_string()),
            max_priority_fee_per_gas: Some("0x3b9aca00".to_string()),
            ..mock_wc_ethereum_transaction()
        };

        let transaction_object = map_transaction_object(&transaction);

        assert_eq!(transaction_object.gas.as_deref(), Some("0x5208"));
        assert_eq!(transaction_object.gas_price, None);
        assert_eq!(transaction_object.max_fee_per_gas, None);
        assert_eq!(transaction_object.max_priority_fee_per_gas, None);
    }

    #[test]
    fn test_the_value_and_token_fields_give_way_to_the_header() {
        let payload = vec![
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Value, SimulationPayloadValue::text(""), SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Token, SimulationPayloadValue::text(""), SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Spender, SimulationPayloadValue::text(""), SimulationPayloadFieldDisplay::Primary),
        ];

        assert_eq!(payload_fields(payload.clone(), false).len(), 3);
        assert_eq!(payload_fields(payload, true).into_iter().map(|field| field.kind).collect::<Vec<_>>(), vec![SimulationPayloadFieldKind::Spender]);
    }

    fn link(chain: Chain, address: String) -> BlockExplorerLink {
        BlockExplorerLink {
            name: "Etherscan".to_string(),
            link: format!("https://etherscan.io/address/{address}?{chain}"),
        }
    }

    #[test]
    fn test_payload_rows_title_by_kind_and_carry_the_copy_the_link_or_the_parsed_timestamp() {
        let address = "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4";
        let fields = vec![
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Spender, SimulationPayloadValue::address(address), SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Expiration, SimulationPayloadValue::timestamp("1662714817"), SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::custom("issuedAt", SimulationPayloadValue::timestamp("2024-01-02T03:04:05.123Z"), SimulationPayloadFieldDisplay::Secondary),
            SimulationPayloadField::custom("statement", SimulationPayloadValue::text("Sign in"), SimulationPayloadFieldDisplay::Secondary),
        ];
        let copy = address_copy(Chain::Ethereum, address.to_string());

        let rows = payload_rows(&fields, Chain::Ethereum, link);

        assert_ne!(copy.display, address, "the row shows the short address");
        let explorer = link(Chain::Ethereum, address.to_string());
        let date = DateTime::from_timestamp_millis;
        assert_eq!(
            rows,
            vec![
                GemListRow::Field {
                    title: GemLocalizedText::RowTitle { title: GemListRowTitle::Spender },
                    value: GemListFieldValue::Address {
                        text: copy.display.clone(),
                        menu: vec![GemRowMenuItem::Copy { copy: copy.clone() }, GemRowMenuItem::view_on(&explorer)],
                        copy,
                        explorer,
                    },
                },
                GemListRow::Field {
                    title: GemLocalizedText::RowTitle { title: GemListRowTitle::Expiration },
                    value: GemListFieldValue::Date { date: date(1_662_714_817_000) },
                },
                GemListRow::Field {
                    title: GemLocalizedText::Text { text: "issuedAt".to_string() },
                    value: GemListFieldValue::Date { date: date(1_704_164_645_123) },
                },
                GemListRow::Field {
                    title: GemLocalizedText::Text { text: "statement".to_string() },
                    value: GemListFieldValue::Text { text: "Sign in".to_string() },
                },
            ]
        );
    }

    #[test]
    fn test_payload_rows_show_a_stake_request_with_localized_action_resource_and_lock_time() {
        let receiver = "TJoSEwEqt7cT3TUwmEoUYnYs5cZR3xSukM";
        let fields = vec![
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Action, SimulationPayloadValue::Action(TransactionType::StakeRewards), SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Recipient, SimulationPayloadValue::address(receiver), SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::Resource, SimulationPayloadValue::Resource(Resource::Energy), SimulationPayloadFieldDisplay::Primary),
            SimulationPayloadField::standard(SimulationPayloadFieldKind::LockTime, SimulationPayloadValue::Duration(Duration::from_secs(2_592_000)), SimulationPayloadFieldDisplay::Primary),
        ];
        let copy = address_copy(Chain::Tron, receiver.to_string());
        let explorer = link(Chain::Tron, receiver.to_string());

        assert_eq!(
            payload_rows(&fields, Chain::Tron, link),
            vec![
                GemListRow::Label {
                    title: GemListRowTitle::Method,
                    text: GemLocalizedText::RowTitle { title: GemListRowTitle::ClaimRewards },
                    tone: GemValueTone::Plain,
                    info: None,
                    progress: false,
                },
                GemListRow::Field {
                    title: GemLocalizedText::RowTitle { title: GemListRowTitle::Recipient },
                    value: GemListFieldValue::Address {
                        text: copy.display.clone(),
                        menu: vec![GemRowMenuItem::Copy { copy: copy.clone() }, GemRowMenuItem::view_on(&explorer)],
                        copy,
                        explorer,
                    },
                },
                GemListRow::Label {
                    title: GemListRowTitle::Resource,
                    text: GemLocalizedText::Resource { resource: Resource::Energy },
                    tone: GemValueTone::Plain,
                    info: None,
                    progress: false,
                },
                GemListRow::Duration {
                    title: GemListRowTitle::LockTime,
                    parts: vec![GemDurationPart { value: 30, unit: GemDurationUnit::Day }],
                    info: None,
                    estimate: false,
                },
            ]
        );
    }

    #[test]
    fn test_named_payload_rows_show_a_known_name_with_the_short_address_on_one_line_and_skip_names_that_repeat_the_address() {
        let address = "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4";
        let other = "0x0000000000000000000000000000000000000001";
        let rows = payload_rows(
            &[
                SimulationPayloadField::standard(SimulationPayloadFieldKind::Spender, SimulationPayloadValue::address(address), SimulationPayloadFieldDisplay::Primary),
                SimulationPayloadField::standard(SimulationPayloadFieldKind::Contract, SimulationPayloadValue::address(other), SimulationPayloadFieldDisplay::Primary),
            ],
            Chain::Ethereum,
            link,
        );
        let name = |address: &str, name: &str| AddressName {
            chain: Chain::Ethereum,
            address: address.to_string(),
            name: name.to_string(),
            address_type: AddressType::Contract,
            status: VerificationStatus::Verified,
            image_url: None,
        };

        let named = named_payload_rows(rows, &[name(&address.to_lowercase(), "Hyperliquid"), name(other, other)]);

        let texts = named
            .iter()
            .map(|row| match row {
                GemListRow::Field {
                    value: GemListFieldValue::Address { text, .. },
                    ..
                } => Some(text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        let copy = address_copy(Chain::Ethereum, address.to_string());
        let other_copy = address_copy(Chain::Ethereum, other.to_string());
        assert_eq!(texts, vec![Some(format!("Hyperliquid ({})", copy.display)), Some(other_copy.display)]);
        assert_eq!(
            address_requests(&named, Chain::Ethereum),
            vec![ChainAddress::new(Chain::Ethereum, address.to_string()), ChainAddress::new(Chain::Ethereum, other.to_string())]
        );
    }

    #[test]
    fn test_wallet_connect_send_transaction_ignores_simulation_error() {
        futures::executor::block_on(async {
            let provider = Arc::new(TestAlienProvider::offline());
            let service = GemSimulationService::new(provider.clone(), Arc::new(GemNodeService::mock()));
            let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../crates/gem_wallet_connect/testdata/solana_sign_all_transactions.json")).unwrap();
            let data = serde_json::json!({ "transaction": fixture["transactions"][0] });

            let result = service
                .simulate_send_transaction(
                    Chain::Solana,
                    WalletConnectTransactionType::Solana {
                        output_type: primitives::TransferDataOutputType::EncodedTransaction,
                    },
                    data.to_string(),
                    "",
                )
                .await
                .unwrap();

            assert_eq!(result, SimulationResult::default());
            assert!(!provider.requested_paths().is_empty());
        });
    }

    #[test]
    fn test_a_transaction_that_grants_authority_is_stopped_when_its_simulation_cannot_confirm_it() {
        let wallet = Pubkey::from_base58(TEST_SOLANA_SENDER).unwrap();
        let request = |discriminant: u8| {
            let mut builder = TransactionBuilder::new(wallet, [7; 32]);
            builder.add_instruction(Instruction {
                program_id: token_program(),
                accounts: vec![AccountMeta::new_writable(Pubkey::new([2; 32])), AccountMeta::new_writable(Pubkey::new([3; 32])), AccountMeta::new_signer(wallet)],
                data: [vec![discriminant], vec![1; 8]].concat(),
            });
            serde_json::json!({ "transaction": encode_base64(&builder.build().unwrap().serialize().unwrap()) }).to_string()
        };
        let (transfer, approve) = (request(3), request(4));
        let failed = r#"{"jsonrpc":"2.0","id":1,"result":{"value":{"err":"AccountNotFound"}}}"#;

        for (data, is_stopped) in [(transfer, false), (approve, true)] {
            for provider in [TestAlienProvider::offline(), TestAlienProvider::with_json(200, failed)] {
                let service = GemSimulationService::new(Arc::new(provider), Arc::new(GemNodeService::mock()));
                let transaction_type = WalletConnectTransactionType::Solana {
                    output_type: primitives::TransferDataOutputType::EncodedTransaction,
                };

                let result = futures::executor::block_on(service.simulate_send_transaction(Chain::Solana, transaction_type, data.clone(), TEST_SOLANA_SENDER)).unwrap();

                assert_eq!(result.warnings == vec![SimulationWarning::account_control_change()], is_stopped);
                assert_eq!(result.has_critical_warning(), is_stopped);
            }
        }
    }

    #[test]
    fn test_wallet_connect_ton_send_without_sender_simulates_as_the_session_account() {
        futures::executor::block_on(async {
            let provider = Arc::new(TestAlienProvider::with_status(200));
            let service = GemSimulationService::new(provider.clone(), Arc::new(GemNodeService::mock()));
            let data = serde_json::json!({
                "messages": [{"address": "EQDa4VOnTYlLvDJ0gZjNYm5PXfSmmtL6Vs6A_CZEtXCNICq_", "amount": "1"}],
                "valid_until": 1785452240,
            });

            service
                .simulate_send_transaction(
                    Chain::Ton,
                    WalletConnectTransactionType::Ton {
                        output_type: primitives::TransferDataOutputType::EncodedTransaction,
                    },
                    data.to_string(),
                    "0:33a14a5a9406979d59b9328898591660b8b1736342b11632efdcc911ab9057cf",
                )
                .await
                .unwrap();

            assert!(provider.requested_paths().iter().any(|path| path.contains("emulateTonConnect")));
        });
    }

    #[test]
    fn test_wallet_connect_sui_send_simulates_as_the_session_account() {
        let session_account = "0x93f65b8c16c263343bbf66cf9f8eef69cb1dbc92d13f0c331b0dcaeb76b4aab6";
        let transaction = include_str!("../../../crates/gem_sui/testdata/transaction_json_transfer.json");
        let mut with_sender: serde_json::Value = serde_json::from_str(transaction).unwrap();
        with_sender["sender"] = session_account.into();
        let requests = [
            serde_json::json!({ "transaction": transaction }),
            serde_json::json!({ "transaction": with_sender.to_string(), "address": "0xa9bd0493f9bd1f792a4aedc1f99d54535a75a46c38fd56a8f2c6b7c8d75817a1", "account": session_account }),
        ];

        for data in requests {
            let provider = Arc::new(TestAlienProvider::with_status(200));
            let service = GemSimulationService::new(provider.clone(), Arc::new(GemNodeService::mock()));
            let transaction_type = WalletConnectTransactionType::Sui {
                output_type: primitives::TransferDataOutputType::EncodedTransaction,
            };

            futures::executor::block_on(service.simulate_send_transaction(Chain::Sui, transaction_type, data.to_string(), session_account)).unwrap();

            assert!(!provider.requested_paths().is_empty(), "{data}");
        }
    }

    #[test]
    fn test_wallet_connect_solana_send_simulates_as_the_session_account_whatever_account_the_dapp_names() {
        let request: serde_json::Value = serde_json::from_str(include_str!("../../../crates/gem_wallet_connect/testdata/solana_send_transaction.json")).unwrap();
        let recipient = "AKnL4NNf3DGWZJS6cPknBuEGnVsV4A4m5tgebLHaRSZ9";
        let requests = [
            request.clone(),
            serde_json::json!({ "transaction": request["transaction"], "pubkey": recipient }),
            serde_json::json!({ "transaction": request["transaction"], "account": recipient }),
            serde_json::json!({ "transaction": request["transaction"], "address": recipient }),
        ];

        for data in requests {
            let provider = Arc::new(TestAlienProvider::with_json(200, include_str!("../../../crates/gem_solana/testdata/simulate_transfer_sol.json")));
            let service = GemSimulationService::new(provider, Arc::new(GemNodeService::mock()));
            let transaction_type = WalletConnectTransactionType::Solana {
                output_type: primitives::TransferDataOutputType::EncodedTransaction,
            };

            let result = futures::executor::block_on(service.simulate_send_transaction(Chain::Solana, transaction_type, data.to_string(), TEST_SOLANA_SENDER)).unwrap();

            let changes = result.balance_changes.into_iter().map(|change| (change.asset_id, change.value)).collect::<Vec<_>>();
            assert_eq!(changes, vec![(AssetId::from_chain(Chain::Solana), BigInt::from(-1_000_005_000i64))], "{data}");
        }
    }

    #[test]
    fn test_wallet_connect_permit2_sign_message_warns_about_an_unlimited_permit() {
        futures::executor::block_on(async {
            let provider = Arc::new(TestAlienProvider::with_json(200, CONTRACT_CODE_RESPONSE));
            let service = GemSimulationService::new(provider, Arc::new(GemNodeService::mock()));
            let data = include_str!("../../../crates/gem_evm/testdata/uniswap_permit2.json").to_string();

            let result = service.simulate_sign_message(Chain::Ethereum, SignDigestType::Eip712, data, "https://app.uniswap.org".to_string()).await.unwrap();

            assert_eq!(
                result.warnings.into_iter().map(|warning| warning.warning).collect::<Vec<_>>(),
                vec![SimulationWarningType::PermitApproval(SimulationWarningApproval {
                    asset_id: AssetId::from_token(Chain::Ethereum, "0xdAC17F958D2ee523a2206206994597C13D831ec7"),
                    value: None,
                })]
            );
        });
    }

    #[test]
    fn test_wallet_connect_set_approval_for_all_warns_with_either_prefix_case() {
        let collection = "0xBC4CA0EdA7647A8aB7C2061c2E118A18a936f13D";
        let calldata = "a22cb46500000000000000000000000011111111111111111111111111111111111111110000000000000000000000000000000000000000000000000000000000000001";

        for prefix in ["0x", "0X"] {
            let provider = Arc::new(TestAlienProvider::with_json(200, CONTRACT_CODE_RESPONSE));
            let service = GemSimulationService::new(provider, Arc::new(GemNodeService::mock()));
            let data = format!(r#"{{"from":"{TEST_EVM_SENDER}","to":"{collection}","data":"{prefix}{calldata}"}}"#);

            let result = futures::executor::block_on(service.simulate_send_transaction(Chain::Ethereum, WalletConnectTransactionType::Ethereum, data, TEST_EVM_SENDER)).unwrap();

            assert_eq!(
                result.warnings.into_iter().map(|warning| warning.warning).collect::<Vec<_>>(),
                vec![SimulationWarningType::NftCollectionApproval(AssetId::from_token(Chain::Ethereum, collection))],
                "{prefix}"
            );
        }
    }
}
