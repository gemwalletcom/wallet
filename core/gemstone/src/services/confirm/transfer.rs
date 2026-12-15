use crate::services::collections::missing;
use crate::services::simulation::{asset_status_rows, warning_rows};
use std::sync::Arc;

use primitives::currency::Currency;
use primitives::{Account, AssetBasic, Chain, SimulationResult, Wallet, WalletId};

use crate::keystore::{GemKeystore, decode_password, keystore_id_for_wallet};
use crate::models::custom_types::GemBigInt;
use crate::models::transaction::GemSignedTransaction;
use crate::payment::GemPaymentService;
use crate::services::confirm::rules::{self, confirm_row_contents, insufficient_funds, is_broadcast, submit_message};
use crate::services::confirm::{GemConfirmError, GemConfirmInput, GemConfirmLoad, GemConfirmRowContent, GemConfirmService, GemConfirmSimulation, GemConfirmSimulationState, GemConfirmation, GemSubmitResult, SendInput};
use payment::PaymentError;

use crate::services::error_text::{GemErrorText, payment_error_text};
use crate::services::explorer::GemExplorerService;
use crate::services::name::GemNameService;
use crate::services::preferences::GemPreferencesService;
use crate::services::swap::GemSwapService;
use crate::services::transfer::rules::TransferInput;
use crate::services::transfer::{GemRecentActivityService, GemTransferData};
use crate::services::wallet::{GemKeystoreAuthentication, GemKeystorePassword};
use primitives::AddressName;
use primitives::BlockExplorerLink;
use primitives::TransactionInputType;
use zeroize::Zeroizing;

#[derive(uniffi::Object)]
pub struct GemConfirmTransferService {
    confirm: Arc<GemConfirmService>,
    explorer: Arc<GemExplorerService>,
    names: Arc<GemNameService>,
    pub(super) keystore: Arc<GemKeystore>,
    password: Arc<dyn GemKeystorePassword>,
    recent_activity: Arc<GemRecentActivityService>,
    preferences: Arc<GemPreferencesService>,
    payment: Arc<GemPaymentService>,
    pub(super) swap: Arc<GemSwapService>,
}

#[uniffi::export]
impl GemConfirmTransferService {
    #[uniffi::constructor]
    pub fn new(
        confirm: Arc<GemConfirmService>,
        explorer: Arc<GemExplorerService>,
        names: Arc<GemNameService>,
        keystore: Arc<GemKeystore>,
        password: Arc<dyn GemKeystorePassword>,
        recent_activity: Arc<GemRecentActivityService>,
        preferences: Arc<GemPreferencesService>,
        payment: Arc<GemPaymentService>,
        swap: Arc<GemSwapService>,
    ) -> Self {
        Self {
            confirm,
            explorer,
            names,
            keystore,
            password,
            recent_activity,
            preferences,
            payment,
            swap,
        }
    }

    pub fn confirmation(self: Arc<Self>, wallet: Wallet, transfer: GemTransferData, simulation: Option<SimulationResult>) -> Arc<GemConfirmation> {
        Arc::new(GemConfirmation::new(self, wallet, transfer, simulation))
    }
}

fn simulation_with_details(chain: Chain, simulation: &SimulationResult, assets: &[AssetBasic], details: GemConfirmSimulation) -> GemConfirmSimulationState {
    GemConfirmSimulationState {
        chain,
        warnings: [warning_rows(&simulation.warnings), asset_status_rows(&simulation.balance_changes, assets)].concat(),
        simulation: Some(details),
    }
}

impl GemConfirmTransferService {
    pub(super) fn address_url(&self, chain: Chain, address: String) -> BlockExplorerLink {
        self.explorer.get_address_url(chain, address)
    }

    pub(super) fn row_contents(&self, transfer: GemTransferData, wallet: Wallet, address_name: Option<AddressName>) -> Vec<GemConfirmRowContent> {
        confirm_row_contents(&transfer, wallet, address_name, |chain, address| self.address_url(chain, address))
    }

    pub(super) fn get_currency(&self) -> Currency {
        self.preferences.get_currency()
    }
    pub(super) fn authentication(&self) -> GemKeystoreAuthentication {
        self.password.authentication().unwrap_or(GemKeystoreAuthentication::None)
    }
    pub(super) fn payment(&self) -> &GemPaymentService {
        &self.payment
    }
    pub(super) fn confirm(&self) -> &GemConfirmService {
        &self.confirm
    }

    pub(super) async fn submit(&self, input: SendInput) -> Result<GemSubmitResult, GemConfirmError> {
        let password = Zeroizing::new(decode_password(&self.password.get_password(false)?));
        let keystore_id = keystore_id_for_wallet(input.wallet.id.id());
        let input = self.with_signed_permit(input, &keystore_id, &password).await?;
        let input_type = &input.confirm.input.transfer.input_type;
        let signed = self.confirm.sign(&input, |account, signer_input| self.keystore.sign(keystore_id, account, signer_input, password.to_vec()))?;
        let (transactions, signatures): (Vec<GemSignedTransaction>, Vec<GemSignedTransaction>) = signed.into_iter().partition(|transaction| is_broadcast(input_type, transaction));
        let data: Vec<String> = signatures.iter().map(|transaction| transaction.data.clone()).collect();
        if transactions.is_empty() {
            let warning = self.report_payment(&input, data.clone(), &signatures).await;
            return Ok(GemSubmitResult::Signed {
                data,
                message: submit_message(input_type, warning),
            });
        }
        let hashes = self.confirm.send(&input, transactions).await?;
        let _ = self.recent_activity.add(input_type.clone(), input.wallet.id.clone()).await;
        let warning = self.report_payment(&input, [hashes.clone(), data].concat(), &signatures).await;
        Ok(GemSubmitResult::Sent {
            hashes,
            message: submit_message(input_type, warning),
        })
    }

    async fn report_payment(&self, input: &SendInput, action_results: Vec<String>, signatures: &[GemSignedTransaction]) -> Option<GemErrorText> {
        let input_type = &input.confirm.input.transfer.input_type;
        let TransactionInputType::Payment { .. } = input_type else {
            return None;
        };
        let warning = match self.payment.confirm(input_type, action_results).await {
            Ok(()) => None,
            Err(error @ PaymentError::Network { .. }) => Some(payment_error_text(error)),
            Err(error) => return Some(payment_error_text(error)),
        };
        if let Some(hash) = self.payment.record_hash(input_type)
            && !signatures.is_empty()
        {
            let record = SendInput {
                network_fee: GemBigInt::from(0),
                ..input.clone()
            };
            self.confirm.store_pending(&record, &[hash], signatures).await;
        }
        warning
    }

    pub(super) fn confirm_input(&self, wallet: Wallet, transfer: GemTransferData) -> Result<GemConfirmInput, GemConfirmError> {
        let chain = transfer.input_type.get_asset().chain();
        let from = wallet.account(chain).cloned().ok_or(GemConfirmError::AccountMissing { chain })?;
        Ok(GemConfirmInput { from, transfer })
    }

    pub(super) fn with_sender_public_key(&self, wallet_id: &WalletId, input: GemConfirmInput) -> Result<GemConfirmInput, GemConfirmError> {
        if !rules::needs_public_key(&input.from) {
            return Ok(input);
        }
        let password = Zeroizing::new(decode_password(&self.password.get_password(false)?));
        let extended_public_key = self
            .keystore
            .public_key(&keystore_id_for_wallet(wallet_id.id()), &input.from, password.to_vec())
            .map_err(|error| GemConfirmError::Load { msg: error.to_string() })?;
        Ok(GemConfirmInput {
            from: Account { extended_public_key, ..input.from },
            ..input
        })
    }

    pub(super) async fn state(&self, wallet_id: WalletId, input: &GemConfirmInput, simulation: Option<SimulationResult>) -> Result<GemConfirmLoad, GemConfirmError> {
        let input_type = input.transfer.input_type.clone();
        let chain = input_type.transaction_asset().chain();
        let (metadata, fee_assets, address_name, simulation) = futures::join!(
            self.confirm.input_metadata(wallet_id.clone(), &input_type, input_type.fee_asset().id),
            self.confirm.fee_assets(wallet_id, chain, self.get_currency()),
            self.names.address_name(chain, input.transfer.recipient.address.clone()),
            self.simulation_seed(&input_type, simulation),
        );
        Ok(GemConfirmLoad {
            transfer: input.transfer.clone(),
            sender: input.from.clone(),
            fee_asset: input_type.fee_asset(),
            metadata: metadata?,
            fee_assets: fee_assets?,
            simulation: simulation?,
            address_name: address_name.unwrap_or_default(),
            fee: None,
        })
    }

    pub(super) async fn simulation_state(&self, input_type: TransactionInputType, simulation: SimulationResult) -> Result<GemConfirmSimulationState, GemConfirmError> {
        let chain = input_type.transaction_asset().chain();
        let assets = self.confirm.ensure_simulation_assets(simulation.asset_ids()).await?;
        let details = self.simulation_details(&input_type, &simulation, &assets);
        let address_names = self.names.get_address_names(details.address_requests(chain)).await.unwrap_or_default();
        Ok(simulation_with_details(chain, &simulation, &assets, details.with_address_names(&address_names)))
    }

    async fn simulation_seed(&self, input_type: &TransactionInputType, simulation: Option<SimulationResult>) -> Result<GemConfirmSimulationState, GemConfirmError> {
        let chain = input_type.transaction_asset().chain();
        let Some(simulation) = simulation else {
            return Ok(GemConfirmSimulationState { chain, warnings: vec![], simulation: None });
        };
        let asset_ids = simulation.asset_ids();
        let assets = self.confirm.asset_basics(asset_ids.clone()).await?;
        if missing(asset_ids, assets.iter().map(|basic| basic.asset.id.clone())).is_empty() {
            return Ok(simulation_with_details(chain, &simulation, &assets, self.simulation_details(input_type, &simulation, &assets)));
        }
        Ok(GemConfirmSimulationState {
            chain,
            warnings: warning_rows(&simulation.warnings),
            simulation: None,
        })
    }

    fn simulation_details(&self, input_type: &TransactionInputType, simulation: &SimulationResult, assets: &[AssetBasic]) -> GemConfirmSimulation {
        let simulation_assets: Vec<_> = assets.iter().map(|basic| basic.asset.clone()).collect();
        GemConfirmSimulation::new(input_type, simulation, &simulation_assets, |chain, address| self.address_url(chain, address))
    }

    pub(super) async fn insufficient_funds(&self, wallet_id: WalletId, transfer: &GemTransferData) -> Option<GemConfirmError> {
        let metadata = self.confirm.input_metadata(wallet_id, &transfer.input_type, transfer.input_type.fee_asset().id).await.ok()?;
        insufficient_funds(transfer, &metadata)
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use primitives::{Account, Asset, Chain, TransactionInputType, Wallet, WalletId};

    use super::super::testkit::{ConfirmTestkit, broadcast_failed};
    use crate::keystore::{GemImportType, decode_password};
    use crate::services::confirm::{GemConfirmInput, SendInput};
    use crate::services::transfer::{GemRecipient, GemTransferData};
    use crate::services::wallet::testkit::TEST_PASSWORD;

    #[test]
    fn test_with_sender_public_key() {
        let testkit = ConfirmTestkit::new(Wallet::mock_with_chains(&[Chain::Aptos]), Wallet::mock_with_chains(&[Chain::Aptos]));
        let stored = testkit.keystore.create_store(GemImportType::mock_multicoin_phrase(vec![Chain::Aptos]), decode_password(TEST_PASSWORD)).unwrap();
        let public_key = stored.accounts[0].public_key.clone().unwrap();
        let wallet_id = WalletId::from_id(&stored.wallet_id).unwrap();
        let input = |public_key: Option<&str>| GemConfirmInput {
            from: Account {
                extended_public_key: public_key.map(str::to_string),
                ..Account::mock(Chain::Aptos, &stored.accounts[0].address)
            },
            transfer: GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Aptos) }),
        };
        let password_reads = || testkit.passwords.create_requests.lock().unwrap().len();

        for missing in [None, Some("")] {
            assert_eq!(testkit.service.with_sender_public_key(&wallet_id, input(missing)).unwrap().from.extended_public_key, Some(public_key.clone()));
        }
        let reads = password_reads();
        assert_eq!(testkit.service.with_sender_public_key(&wallet_id, input(Some(&public_key))).unwrap().from.extended_public_key, Some(public_key));
        assert_eq!(password_reads(), reads, "a stored key needs no password");
    }

    #[test]
    fn test_a_submit_signs_in_core_with_one_password_read() {
        block_on(async {
            let testkit = ConfirmTestkit::new(Wallet::mock_with_chains(&[Chain::Ethereum]), Wallet::mock_with_chains(&[Chain::Ethereum]));
            let wallet = testkit.keystore_wallet();
            let address = wallet.accounts[0].address.clone();
            let transfer = GemTransferData {
                recipient: GemRecipient::address(address),
                ..GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::mock_eth() })
            };

            let error = Box::pin(testkit.service.submit(SendInput::mock_signed_by(wallet, transfer, None))).await.unwrap_err();

            assert_eq!(testkit.passwords.create_requests.lock().unwrap().clone(), vec![false], "the password is read once for the whole submit");
            assert!(broadcast_failed(&error), "signing succeeded and only the broadcast failed: {error:?}");
        });
    }
}
