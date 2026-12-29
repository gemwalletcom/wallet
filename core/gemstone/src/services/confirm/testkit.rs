use num_bigint::BigInt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gem_bitcoin::models::BitcoinUTXO;
use gem_client::testkit::MockClient;
use gem_jsonrpc::testkit::mock_jsonrpc_transport;
use primitives::{ApplicationMetadata, Asset, AssetId, Chain, PlatformStore, SimulationHeader, SimulationResult, TransactionFee, TransactionLoadMetadata, TransferDataExtra, Wallet, WalletId};

use super::GemConfirmError;
use super::{
    ConfirmSession, ConfirmState, ConfirmTransaction, GemConfirmData, GemConfirmFee, GemConfirmFeeSelection, GemConfirmInput, GemConfirmLoad, GemConfirmMetadata, GemConfirmService, GemConfirmSimulation, GemConfirmSimulationState,
    GemConfirmTransferService, GemConfirmation, GemFeeAsset, GemNetworkFeeChange, GemSubmitResult, SendInput,
};
use crate::api::{GemApiClient, GemDeviceApiClient, GemStaticApiClient};
use crate::gateway::GemGateway;
use crate::keystore::GemKeystore;
use crate::keystore::{GemImportType, decode_password};
use crate::payment::GemPaymentService;
use crate::services::amount::model::GemNumberFormat;
use crate::services::assets::GemAssetsService;
use crate::services::assets::rules::default_asset_basic;
use crate::services::assets::testkit::MemoryAssetStore;
use crate::services::balance::testkit::MemoryBalanceStore;
use crate::services::balance::{GemAssetBalance, GemBalanceRequirement, GemBalanceService};
use crate::services::config::GemConfigService;
use crate::services::explorer::GemExplorerService;
use crate::services::name::GemNameService;
use crate::services::nft::{GemNftService, testkit::MemoryNftStore};
use crate::services::node::GemNodeService;
use crate::services::preferences::{GemPreferencesService, testkit::MemoryPreferencesStore};
use crate::services::price::{GemPriceService, testkit::MemoryPriceStore};
use crate::services::scan::GemScanService;
use crate::services::simulation::GemSimulationService;
use crate::services::stake::GemStakeService;
use crate::services::stake::testkit::UnusedStakeStore;
use crate::services::stream::testkit::SubscriptionTestkit;
use crate::services::swap::GemSwapService;
use crate::services::swap::testkit::MemorySwapStore;
use crate::services::transaction_state::GemTransactionStateService;
use crate::services::transaction_state::testkit::{MemoryTransactionStateStore, RecordingTransactionStatus};
use crate::services::transfer::{GemRecentActivityService, testkit::MemoryRecentActivityStore};
use crate::services::transfer::{GemRecipient, GemTransferData};
use crate::services::wallet::testkit::{MemoryAddressStore, MemoryKeystorePassword, MemoryWalletStore, TEST_PASSWORD};
use crate::services::wallet_preferences::{GemWalletPreferencesService, testkit::MemoryWalletPreferencesStore};
use crate::services::wallet_session::GemWalletSessionService;
use crate::testkit::{EmptyPreferences, TestAlienProvider};
use primitives::known_assets::{TEMPO_PATHUSD, TEMPO_USDT0};
use primitives::swap::{Permit2ApprovalData, SwapData, SwapQuoteData};
use primitives::testkit::json_rpc::load_json_rpc_result;
use primitives::testkit::signer_mock::{TEST_EVM_RECIPIENT, TEST_EVM_SENDER, TEST_SOLANA_SENDER};
use primitives::testkit::temp_dir::TempDir;
use primitives::{Account, FeePriority, GasPriceType, SwapProvider, TransactionInputType, TransferAmount, UTXO};
use swapper::Quote;
use swapper::testkit::MockSwapper;

pub struct ConfirmTestkit {
    pub wallet: Wallet,
    pub service: Arc<GemConfirmTransferService>,
    pub confirm: Arc<GemConfirmService>,
    pub balances: Arc<MemoryBalanceStore>,
    pub transaction_store: Arc<MemoryTransactionStateStore>,
    pub transactions: Arc<GemTransactionStateService>,
    pub status: Arc<RecordingTransactionStatus>,
    pub keystore: Arc<GemKeystore>,
    pub passwords: Arc<MemoryKeystorePassword>,
    pub wallet_preferences: Arc<GemWalletPreferencesService>,
    pub assets: Arc<MemoryAssetStore>,
    pub _directory: TempDir,
}

impl ConfirmTestkit {
    pub fn new(wallet: Wallet) -> Self {
        Self::with_provider(wallet, TestAlienProvider::with_status(503))
    }

    pub fn with_selected_wallet(wallet: Wallet, selected_wallet: Wallet) -> Self {
        Self::build(wallet, selected_wallet, Arc::new(TestAlienProvider::with_status(503)), GemSwapService::mock(Arc::new(MemorySwapStore::default())))
    }

    pub fn with_provider(wallet: Wallet, provider: impl Into<Arc<TestAlienProvider>>) -> Self {
        Self::build(wallet.clone(), wallet, provider.into(), GemSwapService::mock(Arc::new(MemorySwapStore::default())))
    }

    pub fn with_swapper(wallet: Wallet, swapper: MockSwapper) -> Self {
        Self::build(wallet.clone(), wallet, Arc::new(TestAlienProvider::with_status(503)), GemSwapService::mock_with_swappers(vec![Box::new(swapper)]))
    }

    pub fn with_tempo_node(fee_loads: Arc<AtomicUsize>) -> Self {
        let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Tempo, TEST_EVM_SENDER)]);
        let testkit = Self::with_provider(wallet.clone(), TestAlienProvider::with_jsonrpc(mock_tempo_node(fee_loads)));
        testkit.assets.assets.lock().unwrap().extend([TEMPO_PATHUSD.clone(), TEMPO_USDT0.clone()].map(default_asset_basic));
        testkit.balances.balances.lock().unwrap().insert(
            wallet.id,
            vec![
                GemAssetBalance {
                    asset_id: TEMPO_USDT0.id.clone(),
                    ..GemAssetBalance::mock_with_available(5_000_000)
                },
                GemAssetBalance::zero(TEMPO_PATHUSD.id.clone()),
            ],
        );
        testkit
    }

    pub fn with_solana_node() -> Self {
        let node = mock_jsonrpc_transport(|method, _| {
            Ok(match method {
                "getBalance" => serde_json::json!({ "value": 1 }),
                "getLatestBlockhash" => serde_json::json!({ "value": { "blockhash": "11111111111111111111111111111111", "lastValidBlockHeight": 1 } }),
                "getRecentPrioritizationFees" => serde_json::json!([]),
                "simulateTransaction" => load_json_rpc_result(include_str!("../../../../crates/gem_solana/testdata/simulate_transfer_sol.json")),
                _ => serde_json::Value::Null,
            })
        });
        let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Solana, TEST_SOLANA_SENDER)]);
        Self::with_provider(wallet, TestAlienProvider::with_jsonrpc(node))
    }

    pub fn with_bitcoin_utxos(available: u64, utxo_values: &[u64]) -> Self {
        let wallet = mock_bitcoin_wallet();
        let utxos: Vec<BitcoinUTXO> = utxo_values
            .iter()
            .map(|value| BitcoinUTXO {
                txid: "0".repeat(64),
                vout: 0,
                value: (*value).into(),
                coinbase: false,
            })
            .collect();
        let utxos = serde_json::to_string(&utxos).unwrap();
        let provider = TestAlienProvider::with_json_by_path(200, &[("/utxo/", utxos.as_str()), ("/estimatefee/", r#"{"result":"0.00002"}"#)]);
        let testkit = Self::with_provider(wallet.clone(), provider);
        testkit.balances.balances.lock().unwrap().insert(
            wallet.id,
            vec![GemAssetBalance {
                asset_id: AssetId::from_chain(Chain::Bitcoin),
                ..GemAssetBalance::mock_with_available(available)
            }],
        );
        testkit
    }

    pub fn set_available(&self, asset_id: &AssetId, available: u32) {
        self.balances
            .balances
            .lock()
            .unwrap()
            .values_mut()
            .flatten()
            .filter(|balance| balance.asset_id == *asset_id)
            .for_each(|balance| balance.available = available.into());
    }

    pub fn confirmation(&self, transfer: GemTransferData, simulation: Option<SimulationResult>) -> Arc<GemConfirmation> {
        let format = GemNumberFormat { decimal_separator: ".".to_string() };
        self.service.clone().confirmation(self.wallet.clone(), transfer, simulation, format)
    }

    fn build(wallet: Wallet, selected_wallet: Wallet, provider: Arc<TestAlienProvider>, swap: GemSwapService) -> Self {
        let preferences_store = Arc::new(MemoryPreferencesStore::default());
        let preferences = Arc::new(GemPreferencesService::new(preferences_store.clone()));
        let selected = Some(selected_wallet.id.clone());
        let wallets = Arc::new(MemoryWalletStore::with_wallets(vec![wallet.clone(), selected_wallet]));
        let session = Arc::new(GemWalletSessionService::mock(wallets, selected));
        let api = Arc::new(GemApiClient::new(provider.clone()));
        let device_api = Arc::new(GemDeviceApiClient::mock(provider.clone()));
        let price = Arc::new(GemPriceService::mock(Arc::new(MemoryPriceStore::default())));
        let asset_store = Arc::new(MemoryAssetStore::default());
        *asset_store.assets.lock().unwrap() = Chain::all().into_iter().map(|chain| default_asset_basic(Asset::from_chain(chain))).collect();
        let gateway = Arc::new(GemGateway::new(provider.clone(), Arc::new(GemNodeService::mock()), preferences_store, Arc::new(EmptyPreferences), asset_store.clone()));
        let assets = Arc::new(GemAssetsService::new(api, gateway.clone(), asset_store.clone(), price.clone(), preferences.clone()));
        let balances = Arc::new(MemoryBalanceStore::with_balances(
            wallet.id.clone(),
            wallet
                .accounts
                .iter()
                .map(|account| GemAssetBalance {
                    asset_id: AssetId::from_chain(account.chain),
                    ..GemAssetBalance::mock_with_available(100)
                })
                .collect(),
        ));
        let balance = Arc::new(GemBalanceService::new(gateway.clone(), balances.clone(), assets.clone(), session.clone(), Arc::new(SubscriptionTestkit::new(&[], &[]).service)));
        let explorer = Arc::new(GemExplorerService::new(preferences.clone()));
        let names = Arc::new(GemNameService::new(device_api.clone(), Arc::new(MemoryAddressStore::default())));
        let stake = Arc::new(GemStakeService::new(
            gateway.clone(),
            Arc::new(GemStaticApiClient::new(provider.clone())),
            Arc::new(UnusedStakeStore),
            assets.clone(),
            names.clone(),
            explorer.clone(),
            preferences.clone(),
            session.clone(),
            primitives::Platform::IOS,
            Arc::new(GemConfigService::new(Arc::new(GemApiClient::new(provider.clone())), preferences.clone(), PlatformStore::Local)),
        ));
        let wallet_preferences = Arc::new(GemWalletPreferencesService::new(Arc::new(MemoryWalletPreferencesStore::default())));
        let nft = Arc::new(GemNftService::new(device_api.clone(), Arc::new(MemoryNftStore::default()), session.clone(), wallet_preferences.clone()));
        let payment = Arc::new(GemPaymentService::new(provider.clone(), assets.clone(), balance.clone()));
        let transaction_store = Arc::new(MemoryTransactionStateStore::default());
        let status = Arc::new(RecordingTransactionStatus::default());
        let transactions = Arc::new(GemTransactionStateService::new(gateway.clone(), transaction_store.clone(), balance.clone(), stake, nft, payment.clone()));
        let confirm = Arc::new(GemConfirmService::new(
            gateway,
            Arc::new(GemSimulationService::new(provider, Arc::new(GemNodeService::mock()))),
            Arc::new(GemScanService::new(device_api)),
            transactions.clone(),
            balance,
            price,
            assets,
            status.clone(),
            wallet_preferences.clone(),
        ));
        let directory = TempDir::new().unwrap();
        let keystore = GemKeystore::new(directory.path().to_string_lossy().to_string()).unwrap();
        let passwords = Arc::new(MemoryKeystorePassword::default());
        let service = Arc::new(GemConfirmTransferService::new(
            confirm.clone(),
            explorer,
            names,
            keystore.clone(),
            passwords.clone(),
            Arc::new(GemRecentActivityService::new(Arc::new(MemoryRecentActivityStore::default()), session)),
            preferences,
            payment,
            Arc::new(swap),
        ));
        Self {
            wallet,
            service,
            confirm,
            balances,
            transaction_store,
            transactions,
            status,
            keystore,
            passwords,
            wallet_preferences,
            assets: asset_store,
            _directory: directory,
        }
    }
}

impl GemConfirmData {
    pub fn mock(chain: Chain, input_type: TransactionInputType) -> Self {
        GemConfirmData {
            input: GemConfirmInput {
                from: Account::mock(chain, "sender"),
                transfer: GemTransferData::mock(input_type),
            },
            fee: TransactionFee {
                gas_price_type: GasPriceType::regular(5),
                fee_asset: AssetId::from_chain(Chain::Solana),
                ..TransactionFee::mock_with_fee(0)
            },
            fee_selection: GemConfirmFeeSelection::Priority { priority: FeePriority::Normal },
            fee_rates: vec![],
            base_fee: None,
            metadata: TransactionLoadMetadata::None,
            simulation: None,
        }
    }

    pub fn mock_bitcoin(value: u64, use_max_amount: bool, utxo_values: &[u64]) -> Self {
        let transfer = GemTransferData {
            use_max_amount,
            ..mock_bitcoin_transfer(value.into())
        };
        let data = Self::mock(Chain::Bitcoin, transfer.input_type.clone());
        GemConfirmData {
            input: GemConfirmInput { transfer, ..data.input },
            fee: TransactionFee { fee: TEST_BITCOIN_FEE.into(), ..data.fee },
            metadata: TransactionLoadMetadata::Bitcoin {
                utxos: utxo_values.iter().map(|value| UTXO::mock_with_value(*value)).collect(),
            },
            ..data
        }
    }

    pub fn mock_cardano(value: u64, use_max_amount: bool, utxo_values: &[u64]) -> Self {
        let transfer = GemTransferData {
            value: value.into(),
            use_max_amount,
            ..GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Cardano) })
        };
        let data = Self::mock(Chain::Cardano, transfer.input_type.clone());
        GemConfirmData {
            input: GemConfirmInput { transfer, ..data.input },
            fee: TransactionFee { fee: TEST_CARDANO_FEE.into(), ..data.fee },
            metadata: TransactionLoadMetadata::Cardano {
                utxos: utxo_values.iter().map(|value| UTXO::mock_with_value(*value)).collect(),
                block_number: 0,
            },
            ..data
        }
    }
}

impl SendInput {
    pub fn mock(chain: Chain, input_type: TransactionInputType) -> Self {
        SendInput {
            wallet: Wallet {
                id: WalletId::Multicoin("wallet".to_string()),
                ..Wallet::mock_with_accounts(vec![Account::mock(chain, "sender")])
            },
            confirm: GemConfirmData::mock(chain, input_type),
            value: BigInt::from(9),
            network_fee: BigInt::from(1),
            simulation: None,
            swap_quote: None,
        }
    }
}

impl GemConfirmMetadata {
    pub fn mock(asset_id: &AssetId, available: u64) -> Self {
        let balance = GemAssetBalance {
            asset_id: asset_id.clone(),
            ..GemAssetBalance::mock_with_available(available)
        };
        GemConfirmMetadata {
            asset_balance: balance.clone(),
            fee_asset_balance: balance,
            prices: vec![],
        }
    }

    pub fn mock_with_fee(asset_id: &AssetId, available: u64, fee_asset_id: &AssetId, fee_available: u64) -> Self {
        GemConfirmMetadata {
            fee_asset_balance: Self::mock(fee_asset_id, fee_available).fee_asset_balance,
            ..Self::mock(asset_id, available)
        }
    }
}

impl GemConfirmFee {
    pub fn mock() -> Self {
        GemConfirmFee {
            formatted: crate::services::assets::rules::fee_amount(&primitives::Asset::from_chain(primitives::Chain::Ethereum), &BigInt::from(1), None, primitives::currency::Currency::USD),
            additional_fees: vec![],
        }
    }
}

impl GemConfirmSimulationState {
    pub fn mock() -> Self {
        GemConfirmSimulationState { warnings: vec![], simulation: None }
    }
}

impl GemConfirmLoad {
    pub fn mock() -> Self {
        let eth = Asset::mock_eth();
        GemConfirmLoad {
            metadata: GemConfirmMetadata::mock(&eth.id, 0),
            fee_asset: eth,
            fee_assets: vec![],
            simulation: GemConfirmSimulationState::mock(),
            address_name: None,
        }
    }
}

impl GemConfirmSimulation {
    pub fn mock() -> Self {
        GemConfirmSimulation {
            primary_fields: vec![],
            secondary_fields: vec![],
            header: None,
            balance_changes: vec![],
            has_critical_warning: false,
        }
    }
}

impl GemConfirmError {
    pub fn mock_insufficient_balance(asset: Asset) -> Self {
        GemConfirmError::InsufficientBalance {
            asset,
            requirement: GemBalanceRequirement::new(10.into(), 0.into()),
        }
    }

    pub fn mock_partial_broadcast() -> Self {
        GemConfirmError::PartialBroadcast {
            hashes: vec!["accepted-transaction".to_string()],
            msg: "rejected".to_string(),
        }
    }
}

impl ConfirmSession {
    pub fn mock() -> Self {
        Self::new(&GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::mock_eth() }))
    }

    pub fn mock_ready() -> Self {
        Self::mock().loaded(ConfirmState::mock())
    }

    pub fn mock_submitting() -> Self {
        Self::mock_ready().tapped().submitted()
    }

    pub fn with(&self, step: impl FnOnce(&mut Self)) -> Self {
        let mut session = self.clone();
        step(&mut session);
        session
    }

    pub fn preloaded(&self, load: GemConfirmLoad) -> Self {
        self.with(|session| session.on_preloaded(session.request.id, load))
    }

    pub fn loaded(&self, state: ConfirmState) -> Self {
        self.with(|session| session.on_loaded(session.request.clone(), state))
    }

    pub fn failed(&self, error: GemConfirmError) -> Self {
        self.with(|session| session.on_load_failed(session.request.id, error))
    }

    pub fn quoted(&self, transfer: GemTransferData) -> Self {
        self.with(|session| session.on_payment_quoted(session.request.id, transfer))
    }

    pub fn reloaded(&self) -> Self {
        self.with(Self::on_reload)
    }

    pub fn refreshed(&self) -> Self {
        self.with(Self::on_refresh)
    }

    pub fn fee(&self, priority: FeePriority) -> Self {
        self.with(|session| session.on_fee_change(GemNetworkFeeChange::selection(GemConfirmFeeSelection::Priority { priority })))
    }

    pub fn fee_paid_in(&self, asset_id: AssetId) -> Self {
        self.with(|session| session.on_fee_change(GemNetworkFeeChange::fee_asset(&asset_id)))
    }

    pub fn paid_with(&self, asset_id: AssetId) -> Self {
        self.with(|session| session.on_payment_asset(asset_id))
    }

    pub fn sheet_acknowledged(&self) -> Self {
        self.with(|session| session.on_sheet_shown(session.request.id))
    }

    pub fn tapped(&self) -> Self {
        self.with(|session| {
            session.on_prepare_submit(session.request.id, &Wallet::mock(), None);
        })
    }

    pub fn submitted(&self) -> Self {
        self.with(|session| {
            session.on_submit();
        })
    }

    pub fn cancelled(&self) -> Self {
        self.with(Self::on_submit_cancelled)
    }

    pub fn send_result(&self, result: Result<GemSubmitResult, GemConfirmError>) -> Self {
        self.with(|session| {
            session.on_submitted(result);
        })
    }
}

impl ConfirmState {
    pub fn mock() -> Self {
        ConfirmState {
            load: GemConfirmLoad::mock(),
            transaction: Some(ConfirmTransaction::mock()),
        }
    }

    pub fn mock_with_error(error: GemConfirmError) -> Self {
        ConfirmState {
            transaction: Some(ConfirmTransaction {
                amount: Err(error),
                ..ConfirmTransaction::mock()
            }),
            ..Self::mock()
        }
    }
}

impl ConfirmTransaction {
    pub fn mock() -> Self {
        ConfirmTransaction {
            data: GemConfirmData::mock(Chain::Ethereum, TransactionInputType::Transfer { asset: Asset::mock_eth() }),
            fee: GemConfirmFee::mock(),
            amount: Ok(TransferAmount::mock()),
            swap_quote: None,
        }
    }
}

pub fn mock_swap_transfer(address: &str, provider: SwapProvider, permit2: Option<Permit2ApprovalData>) -> GemTransferData {
    GemTransferData {
        recipient: GemRecipient::address(address.to_string()),
        value: 5.into(),
        ..GemTransferData::mock(TransactionInputType::Swap {
            from_asset: Asset::mock_eth(),
            to_asset: Asset::mock_erc20(),
            swap_data: SwapData {
                data: SwapQuoteData { permit2, ..SwapQuoteData::mock() },
                ..SwapData::mock_with_provider(provider)
            },
        })
    }
}

const TEST_TRON_SENDER: &str = "TJRyWwFs9wTFGZg3JbrVriFbNfCug5tDeC";
pub const TEST_TRON_RECIPIENT: &str = "THTR75o8xXAgCTQqpiot2AFRAjvW1tSbVV";

pub fn mock_tron_wallet() -> Wallet {
    Wallet::mock_with_accounts(vec![Account::mock(Chain::Tron, TEST_TRON_SENDER)])
}

pub fn mock_tron_transfer(value: BigInt) -> GemTransferData {
    GemTransferData {
        recipient: GemRecipient::address(TEST_TRON_RECIPIENT.into()),
        value,
        ..GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Tron) })
    }
}

pub fn mock_tron_dapp_transfer() -> GemTransferData {
    GemTransferData {
        recipient: GemRecipient::address(TEST_TRON_RECIPIENT.into()),
        ..GemTransferData::mock(TransactionInputType::Generic {
            asset: Asset::from_chain(Chain::Tron),
            metadata: ApplicationMetadata::mock(),
            extra: TransferDataExtra::default(),
        })
    }
}

pub fn mock_unlimited_approval_simulation(asset_id: AssetId) -> SimulationResult {
    SimulationResult {
        header: Some(SimulationHeader { asset_id, value: None, is_unlimited: true }),
        ..SimulationResult::new(vec![], vec![])
    }
}

pub fn mock_tempo_transfer() -> GemTransferData {
    GemTransferData {
        recipient: GemRecipient::address(TEST_EVM_RECIPIENT.into()),
        value: 1_000_000.into(),
        ..GemTransferData::mock(TransactionInputType::Transfer { asset: TEMPO_USDT0.clone() })
    }
}

const TEST_BITCOIN_SENDER: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
const TEST_BITCOIN_RECIPIENT: &str = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
pub const TEST_BITCOIN_FEE: u64 = 423;
pub const TEST_CARDANO_FEE: u64 = 168_479;

pub fn mock_tempo_node(fee_loads: Arc<AtomicUsize>) -> MockClient {
    mock_jsonrpc_transport(move |method, params| {
        Ok(match method {
            "eth_getTransactionCount" => serde_json::json!("0x1"),
            "eth_estimateGas" => {
                fee_loads.fetch_add(1, Ordering::SeqCst);
                serde_json::json!("0x5208")
            }
            "eth_feeHistory" => {
                let rewards = vec!["0x0"; params[2].as_array().map_or(0, Vec::len)];
                serde_json::json!({ "oldestBlock": "0x1", "baseFeePerGas": ["0x4a817c800", "0x4a817c800"], "gasUsedRatio": [0.5], "reward": [rewards] })
            }
            "eth_call" => serde_json::json!(format!("0x{}", "0".repeat(64))),
            _ => serde_json::Value::Null,
        })
    })
}

pub fn mock_bitcoin_wallet() -> Wallet {
    Wallet::mock_with_accounts(vec![Account::mock(Chain::Bitcoin, TEST_BITCOIN_SENDER)])
}

pub fn mock_bitcoin_transfer(value: BigInt) -> GemTransferData {
    GemTransferData {
        recipient: GemRecipient::address(TEST_BITCOIN_RECIPIENT.into()),
        value,
        ..GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::mock_btc() })
    }
}

pub fn broadcast_failed(error: &GemConfirmError) -> bool {
    match error {
        GemConfirmError::Offline | GemConfirmError::Network { .. } | GemConfirmError::Broadcast { .. } | GemConfirmError::PartialBroadcast { .. } => true,
        GemConfirmError::ScanMalicious
        | GemConfirmError::ScanSuspiciousAsset
        | GemConfirmError::ScanMemoRequired { .. }
        | GemConfirmError::FeeRatesMissing
        | GemConfirmError::Load { .. }
        | GemConfirmError::Record { .. }
        | GemConfirmError::AccountMissing { .. }
        | GemConfirmError::ExternallyControlledAccount { .. }
        | GemConfirmError::BalanceMissing { .. }
        | GemConfirmError::InsufficientBalance { .. }
        | GemConfirmError::InsufficientNetworkFee { .. }
        | GemConfirmError::MinimumAccountBalanceTooLow { .. }
        | GemConfirmError::DestinationAccountActivation { .. }
        | GemConfirmError::BelowSwapMinimum { .. }
        | GemConfirmError::SenderMismatch { .. }
        | GemConfirmError::Sign { .. }
        | GemConfirmError::InvalidRequest { .. }
        | GemConfirmError::ApprovalInvalid { .. }
        | GemConfirmError::Payment { .. }
        | GemConfirmError::Cancelled => false,
    }
}

impl ConfirmTestkit {
    pub fn keystore_wallet(&self) -> Wallet {
        let stored = self.keystore.create_store(GemImportType::mock_private_key(), decode_password(TEST_PASSWORD)).unwrap();
        Wallet {
            id: WalletId::from_id(&stored.wallet_id).unwrap(),
            ..Wallet::mock_with_accounts(vec![Account::mock(Chain::Ethereum, &stored.accounts[0].address)])
        }
    }
}

impl SendInput {
    pub fn mock_signed_by(wallet: Wallet, transfer: GemTransferData, swap_quote: Option<Quote>) -> Self {
        let address = wallet.accounts[0].address.clone();
        let confirm = GemConfirmData::mock(Chain::Ethereum, transfer.input_type.clone());
        SendInput {
            wallet,
            confirm: GemConfirmData {
                input: GemConfirmInput {
                    from: Account::mock(Chain::Ethereum, &address),
                    transfer,
                },
                metadata: TransactionLoadMetadata::Evm { nonce: 0, chain_id: 1, contract_call: None },
                ..confirm
            },
            swap_quote,
            ..SendInput::mock(Chain::Ethereum, TransactionInputType::Transfer { asset: Asset::mock_eth() })
        }
    }
}

pub fn gwei(value: u64) -> BigInt {
    BigInt::from(value) * 1_000_000_000
}

impl GemNetworkFeeChange {
    pub fn selection(selection: GemConfirmFeeSelection) -> Self {
        Self {
            selection: Some(selection),
            fee_asset_id: None,
        }
    }

    pub fn fee_asset(asset_id: &AssetId) -> Self {
        Self {
            selection: None,
            fee_asset_id: Some(asset_id.clone()),
        }
    }
}

impl GemFeeAsset {
    pub fn mock(asset: Asset) -> Self {
        let balance = GemAssetBalance {
            asset_id: asset.id.clone(),
            ..GemAssetBalance::mock_with_available(1)
        };
        Self {
            row: super::rules::fee_asset_row(&asset, &balance, None, &primitives::currency::Currency::USD),
            asset,
        }
    }
}
