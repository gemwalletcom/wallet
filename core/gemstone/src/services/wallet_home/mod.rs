pub mod rules;
#[cfg(test)]
pub(crate) mod testkit;

use std::sync::Arc;

use crate::services::localization::GemLocalizedText;
use primitives::{Asset, AssetFiatValue, AssetId, Banner, Currency, DateTime, NFTData, TotalFiatValue, Wallet, WalletId, WalletListItem};

use crate::services::asset_discovery::GemAssetDiscoveryService;
use crate::services::assets::model::{GemRowText, GemValueHeader, GemValueHeaderSubtitleIcon};
use crate::services::assets::rules::asset_sections;
use crate::services::balance::GemBalanceService;
use crate::services::balance::rules as balance_rules;
use crate::services::banner::{GemBannerContext, GemBannerKey, GemBannerService, GemWalletBanner};
use crate::services::error::GemServiceError;
use crate::services::nft::model::{GemNftEntry, GemNftList};
use crate::services::nft::rules as nft_rules;
use crate::services::preferences::GemPreferencesService;
use crate::services::toast::GemToast;
use crate::services::wallet::model::GemWalletRow;
use crate::services::wallet::rules as wallet_rules;
use crate::services::wallet_preferences::{GemDiscoveryStep, GemWalletPreferencesService};
use crate::services::wallet_session::GemWalletSessionService;
pub use rules::GemPerpetualCollateral;

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemWalletHomeViewState {
    pub wallet_row: GemWalletRow,
    pub header: GemValueHeader,
    pub show_collections: bool,
    pub shows_perpetuals: bool,
    pub banner: Option<GemWalletBanner>,
    pub pinned_asset_ids: Vec<AssetId>,
    pub asset_ids: Vec<AssetId>,
}

#[derive(uniffi::Object)]
pub struct GemWalletHomeService {
    balances: Arc<GemBalanceService>,
    discovery: Arc<GemAssetDiscoveryService>,
    banners: Arc<GemBannerService>,
    wallet_preferences: Arc<GemWalletPreferencesService>,
    preferences: Arc<GemPreferencesService>,
    session: Arc<GemWalletSessionService>,
}

#[uniffi::export]
impl GemWalletHomeService {
    #[uniffi::constructor]
    pub fn new(
        balances: Arc<GemBalanceService>,
        discovery: Arc<GemAssetDiscoveryService>,
        banners: Arc<GemBannerService>,
        wallet_preferences: Arc<GemWalletPreferencesService>,
        preferences: Arc<GemPreferencesService>,
        session: Arc<GemWalletSessionService>,
    ) -> Self {
        Self {
            balances,
            discovery,
            banners,
            wallet_preferences,
            preferences,
            session,
        }
    }

    pub fn get_currency(&self) -> Currency {
        self.preferences.get_currency()
    }

    pub fn view_state(&self, wallet: Wallet, balances: Vec<AssetFiatValue>, perpetual: Option<GemPerpetualCollateral>, banners: Vec<Banner>, asset_ids: Vec<AssetId>, pinned_asset_ids: Vec<AssetId>) -> GemWalletHomeViewState {
        let chains = wallet.chains();
        let wallet_type = wallet.wallet_type;
        let wallet_row = wallet_rules::row(&WalletListItem::from(&wallet));
        let is_wallet_empty = balances.iter().all(|balance| balance.amount == 0.0);
        let total_value = self.total_fiat_value(wallet.id.clone(), balances, perpetual);
        let visible_banners = self.banners.visible_banners(&GemBannerContext::wallet(wallet, is_wallet_empty), banners);
        let currency = self.preferences.get_currency();
        let header = balance_rules::total_header(&total_value, currency);
        let sections = asset_sections(asset_ids, pinned_asset_ids, false, Vec::new());
        GemWalletHomeViewState {
            wallet_row,
            header: GemValueHeader {
                icon: None,
                title: GemLocalizedText::Number { number: header.total },
                subtitle_icon: header.pnl.is_some().then_some(GemValueHeaderSubtitleIcon::Chart),
                subtitle: header.pnl.map(|text| GemRowText { text, tone: header.pnl_tone }),
                actions: Some(rules::header_actions(wallet_type, &chains, rules::header_buttons_enabled(&visible_banners))),
            },
            show_collections: self.preferences.show_collections(wallet_type, chains.clone()),
            shows_perpetuals: self.preferences.show_perpetuals(wallet_type, chains),
            banner: visible_banners.into_iter().next().map(|row| self.banners.wallet_banner(row)),
            pinned_asset_ids: sections.pinned,
            asset_ids: sections.assets,
        }
    }

    pub fn collections(&self, nfts: Vec<NFTData>) -> Vec<GemNftEntry> {
        nft_rules::entries(nft_rules::list_items(nfts, GemNftList::Collections))
    }

    pub async fn update_balances(&self, asset_ids: Vec<AssetId>) -> Result<(), GemServiceError> {
        self.balances.update(self.session.current_wallet_id()?, asset_ids).await
    }

    pub fn shows_initial_loading(&self) -> bool {
        let Ok(wallet_id) = self.session.current_wallet_id() else {
            return false;
        };
        let completed = self.wallet_preferences.is_initial_load_completed(wallet_id.clone(), GemDiscoveryStep::Assets);
        rules::shows_initial_loading(completed, self.wallet_preferences.get_assets_timestamp(wallet_id))
    }

    pub async fn refresh(&self) -> Result<(), GemServiceError> {
        let wallet_id = self.session.current_wallet_id()?;
        let assets_timestamp = self.wallet_preferences.get_assets_timestamp(wallet_id.clone());
        if let Some(wallet) = self.session.get_wallet(wallet_id.clone()).await?
            && wallet_rules::is_new_wallet(&wallet.source, assets_timestamp > 0)
        {
            return self.wallet_preferences.set_assets_timestamp(wallet_id, DateTime::now().timestamp() as u64);
        }
        let (balances, discovery) = futures::join!(self.balances.update_enabled_balances(wallet_id.clone()), self.discovery.discover(wallet_id));
        balances?;
        discovery
    }

    pub async fn refresh_nfts(&self) -> Result<(), GemServiceError> {
        self.discovery.discover_nfts(self.session.current_wallet_id()?).await
    }

    pub async fn set_asset_pinned(&self, asset: Asset, pinned: bool) -> Result<GemToast, GemServiceError> {
        self.balances.set_asset_pinned(self.session.current_wallet_id()?, asset.id, pinned).await?;
        Ok(GemToast::pinned(asset.name, pinned))
    }

    pub async fn set_assets_enabled(&self, asset_ids: Vec<AssetId>, enabled: bool) -> Result<(), GemServiceError> {
        self.balances.set_assets_enabled(self.session.current_wallet_id()?, asset_ids, enabled).await
    }

    pub async fn close_banner(&self, key: GemBannerKey) -> Result<(), GemServiceError> {
        self.banners.close(key).await
    }
}

impl GemWalletHomeService {
    fn total_fiat_value(&self, wallet_id: WalletId, balances: Vec<AssetFiatValue>, collateral: Option<GemPerpetualCollateral>) -> TotalFiatValue {
        let mode = self.wallet_preferences.get_perpetual_account_mode(wallet_id);
        balance_rules::total_fiat_value(&rules::wallet_balances(balances, collateral, mode))
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use primitives::{AssetId, Chain};

    use super::testkit::WalletHomeTestkit;
    use crate::services::assets::model::GemHeaderActions;
    use crate::services::wallet_preferences::GemDiscoveryStep;
    use primitives::{AssetFiatValue, Banner, BannerEvent, BannerState, NFTData, VerificationStatus, Wallet, WalletSource, WalletType};

    #[test]
    fn test_the_home_state_answers_whether_perpetuals_show() {
        let testkit = WalletHomeTestkit::with_status(200);
        let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::HyperCore]);

        testkit.preferences.set_perpetual_enabled(true).unwrap();
        assert!(testkit.service.view_state(wallet.clone(), vec![], None, vec![], vec![], vec![]).shows_perpetuals);

        testkit.preferences.set_perpetual_enabled(false).unwrap();
        assert!(!testkit.service.view_state(wallet, vec![], None, vec![], vec![], vec![]).shows_perpetuals);
    }

    #[test]
    fn test_the_header_buttons_follow_the_banners_the_screen_shows() {
        let testkit = WalletHomeTestkit::with_status(200);
        let warning = |state| Banner::mock(BannerEvent::AccountBlockedMultiSignature, state);
        let buttons_enabled = |banners: Vec<Banner>| match testkit.service.view_state(Wallet::mock(), vec![], None, banners, vec![], vec![]).header.actions {
            Some(GemHeaderActions::Buttons { buttons }) => buttons.iter().all(|button| button.is_enabled),
            Some(GemHeaderActions::WatchOnly) | None => true,
        };

        assert!(!buttons_enabled(vec![warning(BannerState::AlwaysActive)]));
        assert!(buttons_enabled(vec![warning(BannerState::Cancelled)]), "a warning the screen does not show cannot block the buttons");
    }

    #[test]
    fn test_the_home_state_lists_pinned_assets_apart_and_no_popular_section() {
        let testkit = WalletHomeTestkit::with_status(200);
        let bitcoin = AssetId::from_chain(Chain::Bitcoin);
        let ethereum = AssetId::from_chain(Chain::Ethereum);
        let tron = AssetId::from_chain(Chain::Tron);

        let state = testkit.service.view_state(Wallet::mock(), vec![], None, vec![], vec![bitcoin.clone(), tron.clone(), ethereum.clone()], vec![tron.clone()]);

        assert_eq!(state.pinned_asset_ids, vec![tron]);
        assert_eq!(state.asset_ids, vec![bitcoin, ethereum], "popular assets stay in the wallet's own order");
    }

    #[test]
    fn test_the_onboarding_banner_shows_only_while_every_balance_is_zero() {
        let testkit = WalletHomeTestkit::with_status(200);
        let onboarding = Banner {
            asset: None,
            ..Banner::mock(BannerEvent::Onboarding, BannerState::Active)
        };
        let value = |amount: f64| AssetFiatValue::mock(amount, 1.0, 0.0);
        let shown = |balances: Vec<AssetFiatValue>| testkit.service.view_state(Wallet::mock(), balances, None, vec![onboarding.clone()], vec![], vec![]).banner.is_some();

        assert!(shown(vec![value(0.0)]));
        assert!(!shown(vec![value(0.0), value(2.0)]));
    }

    #[test]
    fn test_the_home_previews_verified_collections_only_where_collections_show() {
        let testkit = WalletHomeTestkit::with_status(200);
        let nfts = vec![NFTData::mock_with("verified", VerificationStatus::Verified, 2), NFTData::mock_with("spam", VerificationStatus::Unverified, 2)];
        let shows_collections = |wallet: Wallet| testkit.service.view_state(wallet, vec![], None, vec![], vec![], vec![]).show_collections;

        assert_eq!(testkit.service.collections(nfts).into_iter().map(|entry| entry.row.title).collect::<Vec<_>>(), vec!["verified"]);
        assert!(shows_collections(Wallet::mock()));
        assert!(
            !shows_collections(Wallet::mock_with_type(WalletType::Single, &[Chain::Bitcoin])),
            "a wallet whose chain has no NFTs shows no collections section"
        );
    }

    #[test]
    fn test_refresh_runs_discovery_even_when_the_balance_update_fails() {
        block_on(async {
            let testkit = WalletHomeTestkit::with_status(503);
            testkit.balances.enabled_asset_ids.lock().unwrap().insert(testkit.wallet_id.clone(), vec![AssetId::from_chain(Chain::Ethereum)]);

            assert!(testkit.service.refresh().await.is_err());

            let paths = testkit.provider.requested_paths();
            assert!(paths.iter().any(|path| path.contains("gemnodes.com")), "the balance branch never reached the gateway: {paths:?}");
            assert!(paths.iter().any(|path| path.contains("devices/assets")), "the discovery branch never ran: {paths:?}");
        })
    }

    #[test]
    fn test_refresh_leaves_the_discovery_steps_incomplete_when_the_api_fails() {
        block_on(async {
            let testkit = WalletHomeTestkit::with_status(503);

            assert!(testkit.service.refresh().await.is_err());

            for step in [GemDiscoveryStep::Assets, GemDiscoveryStep::Transactions] {
                assert!(!testkit.wallet_preferences.is_initial_load_completed(testkit.wallet_id.clone(), step), "{step:?} was marked complete after a failed refresh");
            }
        })
    }

    #[test]
    fn test_refresh_never_waits_on_nfts_and_refresh_nfts_loads_them() {
        block_on(async {
            let testkit = WalletHomeTestkit::with_status(503);

            assert!(testkit.service.refresh().await.is_err());
            assert!(!testkit.provider.requested_paths().iter().any(|path| path.contains("devices/nft-assets")));

            assert!(testkit.service.refresh_nfts().await.is_err());
            assert!(testkit.provider.requested_paths().iter().any(|path| path.contains("devices/nft-assets")));
            assert!(!testkit.wallet_preferences.is_initial_load_completed(testkit.wallet_id.clone(), GemDiscoveryStep::Nfts));
        })
    }

    #[test]
    fn test_a_new_wallet_asks_the_network_only_from_its_second_refresh() {
        block_on(async {
            let testkit = WalletHomeTestkit::with_wallet(
                503,
                Wallet {
                    source: WalletSource::Create,
                    ..Wallet::mock()
                },
            );
            testkit.balances.enabled_asset_ids.lock().unwrap().insert(testkit.wallet_id.clone(), vec![AssetId::from_chain(Chain::Ethereum)]);

            testkit.service.refresh().await.unwrap();

            assert!(testkit.provider.requested_paths().is_empty(), "a wallet created a moment ago has nothing to discover");
            assert!(testkit.wallet_preferences.get_assets_timestamp(testkit.wallet_id.clone()) > 0);

            assert!(testkit.service.refresh().await.is_err());

            let paths = testkit.provider.requested_paths();
            assert!(paths.iter().any(|path| path.contains("gemnodes.com")), "a later refresh must fetch balances: {paths:?}");
            assert!(paths.iter().any(|path| path.contains("devices/assets")), "a later refresh must discover: {paths:?}");
        })
    }

    #[test]
    fn test_shows_initial_loading_until_the_assets_step_completes() {
        block_on(async {
            let testkit = WalletHomeTestkit::with_status(503);

            assert!(testkit.service.shows_initial_loading());

            testkit.wallet_preferences.set_initial_load_completed(testkit.wallet_id.clone(), GemDiscoveryStep::Assets).unwrap();

            assert!(!testkit.service.shows_initial_loading());
        })
    }
}
