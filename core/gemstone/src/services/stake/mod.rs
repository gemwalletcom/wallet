pub mod model;
pub mod rules;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;

use std::collections::HashMap;
use std::sync::Arc;

use primitives::{Asset, AssetId, Chain, Currency, DateTime, Delegation, DelegationBase, DelegationValidator, Feature, Platform, WalletId, WalletType};

use crate::api::GemStaticApiClient;
use crate::gateway::GemGateway;
use crate::models::list::{GemInfoTopic, GemListRow};
use crate::models::state::GemLoadState;
use crate::services::assets::GemAssetsService;
use crate::services::config::GemConfigService;
use crate::services::error::{GemServiceError, required_account};
use crate::services::explorer::GemExplorerService;
use crate::services::name::GemNameService;
use crate::services::preferences::GemPreferencesService;
use crate::services::wallet_session::GemWalletSessionService;

pub use model::{
    GemDelegationAction, GemDelegationActionItem, GemDelegationActionTarget, GemDelegationDestination, GemDelegationDetails, GemDelegationRecord, GemDelegationStatus, GemStakeAction, GemStakeActionItem, GemStakeActionKind,
    GemStakeAmountInput, GemStakeAmountSelection, GemStakeDelegationItem, GemStakeDestination, GemStakeInput, GemStakeSection, GemStakeViewState, GemValidatorRow,
};
pub use store::GemStakeStore;

use crate::models::list::{GemGroup, GemGroupList, GemListItem};

#[derive(uniffi::Object)]
pub struct GemStakeService {
    gateway: Arc<GemGateway>,
    static_api: Arc<GemStaticApiClient>,
    store: Arc<dyn GemStakeStore>,
    assets: Arc<GemAssetsService>,
    names: Arc<GemNameService>,
    explorer: Arc<GemExplorerService>,
    preferences: Arc<GemPreferencesService>,
    session: Arc<GemWalletSessionService>,
    platform: Platform,
    config: Arc<GemConfigService>,
}

#[uniffi::export]
impl GemStakeService {
    #[uniffi::constructor]
    pub fn new(
        gateway: Arc<GemGateway>,
        static_api: Arc<GemStaticApiClient>,
        store: Arc<dyn GemStakeStore>,
        assets: Arc<GemAssetsService>,
        names: Arc<GemNameService>,
        explorer: Arc<GemExplorerService>,
        preferences: Arc<GemPreferencesService>,
        session: Arc<GemWalletSessionService>,
        platform: Platform,
        config: Arc<GemConfigService>,
    ) -> Self {
        Self {
            gateway,
            static_api,
            store,
            assets,
            names,
            explorer,
            preferences,
            session,
            platform,
            config,
        }
    }

    pub fn get_currency(&self) -> Currency {
        self.preferences.get_currency()
    }

    pub fn stake_validator_options(&self, chain: Chain, input: GemStakeAmountInput, validators: Vec<DelegationValidator>) -> GemGroupList {
        let options = rules::validator_options(chain, &input, validators);
        let with_menu = |item: GemListItem| match item {
            GemListItem::Validator { row, is_selected } => GemListItem::Validator {
                row: GemValidatorRow {
                    menu: rules::validator_menu(
                        &row.validator,
                        rules::validator_explorer_address(&row.validator).and_then(|address| self.explorer.get_validator_url(row.validator.chain, address)),
                    ),
                    ..row
                },
                is_selected,
            },
            item => item,
        };
        GemGroupList {
            groups: options
                .groups
                .into_iter()
                .map(|group| GemGroup {
                    items: group.items.into_iter().map(with_menu).collect(),
                    ..group
                })
                .collect(),
            phase: options.phase,
        }
    }

    pub async fn refresh(&self, chain: Chain) -> GemLoadState {
        GemLoadState::of(&self.sync(chain).await)
    }

    pub fn stake_view_state(&self, input: GemStakeInput) -> GemStakeViewState {
        rules::stake_view_state(input, self.platform, self.unavailable_topic().as_ref())
    }

    pub fn delegation_details(&self, wallet_type: WalletType, delegation: Delegation, asset: Asset, price: Option<f64>, currency: Currency, validators: Vec<DelegationValidator>) -> GemDelegationDetails {
        let rows = self.delegation_rows(delegation.clone());
        rules::delegation_details(wallet_type, &delegation, &asset, price, currency, rows, &validators, self.unavailable_topic().as_ref(), DateTime::now())
    }
}

impl GemStakeService {
    fn unavailable_topic(&self) -> Option<GemInfoTopic> {
        self.config.unavailable_topic(Feature::Staking)
    }

    pub fn delegation_rows(&self, delegation: Delegation) -> Vec<GemListRow> {
        rules::delegation_rows(&delegation, DateTime::now())
    }

    pub async fn sync(&self, chain: Chain) -> Result<(), GemServiceError> {
        let (wallet_id, address) = self.current_account(chain).await?;
        self.sync_wallet(wallet_id, chain, address).await
    }

    pub async fn sync_wallet(&self, wallet_id: WalletId, chain: Chain, address: String) -> Result<(), GemServiceError> {
        let apr = self.assets.asset_properties(AssetId::from_chain(chain)).await?.and_then(|properties| properties.staking_apr).unwrap_or_default();
        let (names, validators, delegation_validators, delegations) = futures::join!(
            self.static_api.client.get_validators(chain),
            self.gateway.get_staking_validators(chain, Some(apr)),
            self.gateway.get_staking_delegation_validators(chain, address.clone()),
            self.gateway.get_staking_delegations(chain, address),
        );
        let names: HashMap<String, String> = match names {
            Ok(validators) => validators.into_iter().map(|validator| (validator.id, validator.name)).collect(),
            Err(_) => rules::validator_names(self.store.get_validators(AssetId::from_chain(chain)).await?),
        };
        self.save_validators(chain, rules::merge_validators(validators?, delegation_validators?, &names)).await?;
        self.save_delegations(wallet_id, chain, delegations?, &names).await
    }

    async fn current_account(&self, chain: Chain) -> Result<(WalletId, String), GemServiceError> {
        let wallet = self.session.require_current_wallet().await?;
        let account = required_account(&wallet, chain)?;
        Ok((wallet.id, account.address))
    }
    async fn save_validators(&self, chain: Chain, validators: Vec<DelegationValidator>) -> Result<(), GemServiceError> {
        if !validators.is_empty() {
            let asset_id = AssetId::from_chain(chain);
            let stored = self.store.get_validators(asset_id.clone()).await?;
            let changed = rules::changed_validators(validators.clone(), &stored);
            let stale_ids = rules::stale_validator_ids(stored, &validators);
            if !changed.is_empty() {
                self.store.save_validators(changed).await?;
            }
            if !stale_ids.is_empty() {
                self.store.deactivate_validators(asset_id, stale_ids).await?;
            }
            self.names.save_names(rules::validator_address_names(&validators)).await?;
        }
        Ok(())
    }

    async fn save_delegations(&self, wallet_id: WalletId, chain: Chain, delegations: Vec<DelegationBase>, names: &HashMap<String, String>) -> Result<(), GemServiceError> {
        let asset_id = AssetId::from_chain(chain);
        let mut validators: HashMap<String, DelegationValidator> = self.store.get_validators(asset_id.clone()).await?.into_iter().map(|validator| (validator.id.clone(), validator)).collect();

        let missing = rules::missing_validators(chain, &delegations, &validators, names);
        if !missing.is_empty() {
            self.store.save_validators(missing.clone()).await?;
            validators.extend(missing.into_iter().map(|validator| (validator.id.clone(), validator)));
        }

        let incoming = rules::delegations_with_state(delegations, &validators);
        let existing_ids = self.store.get_delegation_ids(wallet_id.clone(), asset_id).await?;
        let delete_ids = rules::stale_delegation_ids(existing_ids, &incoming);
        self.store.update_delegations(wallet_id, incoming.into_iter().map(GemDelegationRecord::new).collect(), delete_ids).await
    }
}

#[cfg(test)]
mod tests {
    use super::model::GemDelegationRecord;
    use super::rules::*;
    use primitives::{AssetId, Chain, DelegationBase, DelegationState, DelegationValidator};
    use std::collections::HashMap;

    #[test]
    fn test_missing_validators_only_for_unknown_ids() {
        let existing: HashMap<_, _> = [("known".to_string(), DelegationValidator::mock_cosmos("known"))].into();
        let delegations = vec![DelegationBase::mock_with_validator("known"), DelegationBase::mock_with_validator("gone"), DelegationBase::mock_with_validator("gone")];
        let names: HashMap<_, _> = [("gone".to_string(), "Gone".to_string())].into();

        let missing = missing_validators(Chain::Cosmos, &delegations, &existing, &names);

        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].id, "gone");
        assert_eq!(missing[0].name, "Gone");
        assert!(!missing[0].is_active);
    }

    #[test]
    fn test_stale_validator_ids_returns_only_ids_missing_from_the_response() {
        let existing = vec![DelegationValidator::mock_cosmos("kept"), DelegationValidator::mock_cosmos("gone")];
        let incoming = vec![DelegationValidator::mock_cosmos("kept"), DelegationValidator::mock_cosmos("fresh")];

        assert_eq!(stale_validator_ids(existing, &incoming), vec!["gone".to_string()]);
        assert!(stale_validator_ids(vec![DelegationValidator::mock_cosmos("kept")], &[DelegationValidator::mock_cosmos("kept")]).is_empty());
        assert!(
            stale_validator_ids(
                vec![DelegationValidator {
                    is_active: false,
                    ..DelegationValidator::mock_cosmos("gone")
                }],
                &[DelegationValidator::mock_cosmos("kept")]
            )
            .is_empty()
        );
    }

    #[test]
    fn test_only_active_delegations_on_inactive_validators_become_inactive() {
        let validators: HashMap<_, _> = [(
            "v".to_string(),
            DelegationValidator {
                is_active: false,
                ..DelegationValidator::mock_cosmos("v")
            },
        )]
        .into();
        let delegations = delegations_with_state(
            vec![
                DelegationBase::mock_with_validator("v"),
                DelegationBase {
                    state: DelegationState::Pending,
                    ..DelegationBase::mock_with_validator("v")
                },
                DelegationBase {
                    state: DelegationState::AwaitingWithdrawal,
                    ..DelegationBase::mock_with_validator("v")
                },
                DelegationBase::mock_with_validator("other"),
            ],
            &validators,
        );
        assert_eq!(
            delegations.iter().map(|delegation| delegation.state).collect::<Vec<_>>(),
            vec![DelegationState::Inactive, DelegationState::Pending, DelegationState::AwaitingWithdrawal, DelegationState::Active]
        );
    }

    #[test]
    fn test_stale_delegation_ids() {
        let incoming = vec![DelegationBase::mock_with_validator("v")];
        let stale = stale_delegation_ids(vec![incoming[0].id(), "old".to_string()], &incoming);
        assert_eq!(stale, vec!["old".to_string()]);
        assert!(stale_delegation_ids(vec!["a".to_string()], &[]).contains(&"a".to_string()));
    }

    #[test]
    fn test_delegation_record_id_keeps_stored_row_ids() {
        let monad = DelegationBase {
            asset_id: AssetId::from_chain(Chain::Monad),
            state: DelegationState::Activating,
            delegation_id: "0xbae:16:activating:0".to_string(),
            validator_id: "16".to_string(),
            ..DelegationBase::mock()
        };
        let token = DelegationBase {
            asset_id: AssetId::from_token(Chain::Ethereum, "0xdAC17F958D2ee523a2206206994597C13D831ec7"),
            state: DelegationState::AwaitingWithdrawal,
            delegation_id: "position".to_string(),
            validator_id: "aave".to_string(),
            ..DelegationBase::mock()
        };

        assert_eq!(GemDelegationRecord::new(monad.clone()).id, "monad_16_activating_0xbae:16:activating:0");
        assert_eq!(GemDelegationRecord::new(token).id, "ethereum_0xdAC17F958D2ee523a2206206994597C13D831ec7_aave_awaitingwithdrawal_position");
        assert_eq!(GemDelegationRecord::new(DelegationBase { balance: 200u32.into(), ..monad.clone() }).id, GemDelegationRecord::new(monad).id);
    }

    #[test]
    fn test_merge_validators_fills_names_and_dedupes() {
        let names: HashMap<_, _> = [("b".to_string(), "Bee".to_string())].into();
        let mut unnamed = DelegationValidator::mock_cosmos("b");
        unnamed.name = String::new();
        let merged = merge_validators(
            vec![DelegationValidator::mock_cosmos("a")],
            vec![
                DelegationValidator {
                    is_active: false,
                    ..DelegationValidator::mock_cosmos("a")
                },
                unnamed,
            ],
            &names,
        );
        assert_eq!(merged.len(), 2);
        assert!(merged[0].is_active);
        assert_eq!(merged[1].name, "Bee");
    }
}
