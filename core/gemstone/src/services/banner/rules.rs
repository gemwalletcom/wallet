use primitives::{AccountDataType, Asset, AssetId, Banner, BannerEvent, BannerState, Chain, ChainAsset, Platform, TransactionInputType, VerificationStatus, Wallet, WalletId, WalletSource, WalletType};

use super::model::{GemAssetBannerDestination, GemBannerButton, GemBannerContent, GemBannerContext, GemBannerDescription, GemBannerIcon, GemBannerItem, GemBannerKey, GemBannerStyle, GemBannerTitle, GemWalletBannerDestination};
use crate::config::chain::account_activation_fee_url;
use crate::config::docs::DocsUrl;
use crate::formatted_number::GemFormattedNumber;
#[cfg(test)]
use crate::models::custom_types::GemBigInt;
use crate::services::transfer::rules as transfer_rules;
use number_formatter::ValueStyle;

const ACCOUNT_ACTIVATION_CHAINS: [Chain; 3] = [Chain::Xrp, Chain::Stellar, Chain::Algorand];
const ACCOUNT_UPGRADE_CHAINS: [Chain; 1] = [Chain::Near];
const TRADE_PERPETUALS_CHAINS: [Chain; 2] = [Chain::HyperCore, Chain::Hyperliquid];

fn is_visible(state: BannerState) -> bool {
    match state {
        BannerState::Active | BannerState::AlwaysActive => true,
        BannerState::Cancelled => false,
    }
}

pub fn default_state(event: BannerEvent) -> BannerState {
    match event {
        BannerEvent::ActivateAsset | BannerEvent::AccountActivation | BannerEvent::AccountBlockedMultiSignature | BannerEvent::SuspiciousAsset => BannerState::AlwaysActive,
        BannerEvent::Stake | BannerEvent::AccountUpgrade | BannerEvent::Onboarding | BannerEvent::TradePerpetuals => BannerState::Active,
    }
}

fn asset_key(chain: Chain, event: BannerEvent) -> GemBannerKey {
    GemBannerKey {
        wallet_id: None,
        asset_id: Some(AssetId::from_chain(chain)),
        event,
    }
}

pub fn setup_keys() -> Vec<GemBannerKey> {
    let stake = Chain::all().into_iter().filter(Chain::is_stake_supported).map(|chain| asset_key(chain, BannerEvent::Stake));
    let trade_perpetuals = TRADE_PERPETUALS_CHAINS.into_iter().map(|chain| asset_key(chain, BannerEvent::TradePerpetuals));
    stake.chain(trade_perpetuals).collect()
}

pub fn wallet_setup_keys(wallet: &Wallet) -> Vec<GemBannerKey> {
    match wallet.source {
        WalletSource::Create => vec![GemBannerKey {
            wallet_id: Some(wallet.id.clone()),
            asset_id: None,
            event: BannerEvent::Onboarding,
        }],
        WalletSource::Import => vec![],
    }
}

fn is_visible_event(event: BannerEvent, context: &GemBannerContext) -> bool {
    let has_asset = context.asset.is_some();
    let can_sign = context.wallet.as_ref().is_some_and(|wallet| wallet.wallet_type.can_sign());
    let has_recovery_phrase = context.wallet.as_ref().is_some_and(|wallet| match wallet.wallet_type {
        WalletType::Multicoin | WalletType::Single => true,
        WalletType::PrivateKey | WalletType::View => false,
    });
    match event {
        BannerEvent::AccountBlockedMultiSignature => can_sign,
        BannerEvent::AccountActivation => can_sign && (!has_asset || !context.has_available_balance),
        BannerEvent::AccountUpgrade => has_recovery_phrase && has_asset && context.has_available_balance,
        BannerEvent::Stake => can_sign && has_asset && !context.has_stake_balance,
        BannerEvent::ActivateAsset => can_sign && has_asset && !context.is_asset_activated,
        BannerEvent::SuspiciousAsset => has_asset && is_suspicious(context),
        BannerEvent::TradePerpetuals => has_asset && context.wallet.as_ref().is_some_and(|wallet| crate::services::perpetual::rules::supports_perpetuals(wallet.wallet_type, &wallet.chains())),
        BannerEvent::Onboarding => !has_asset && context.is_wallet_empty,
    }
}

pub fn banner_content(event: BannerEvent, asset: Option<&Asset>, state: BannerState) -> GemBannerContent {
    let style = match event {
        BannerEvent::Onboarding => GemBannerStyle::Welcome,
        _ => GemBannerStyle::List,
    };
    GemBannerContent {
        icon: banner_icon(event, asset.map(|asset| asset.id.chain)),
        title: banner_title(event, asset),
        description: banner_description(event, asset),
        buttons: match style {
            GemBannerStyle::Welcome => vec![GemBannerButton::Buy, GemBannerButton::Receive],
            GemBannerStyle::List => Vec::new(),
        },
        can_close: state != BannerState::AlwaysActive,
        style,
    }
}

pub fn wallet_destination(event: BannerEvent, asset: Option<&Asset>, platform: Platform) -> Option<GemWalletBannerDestination> {
    banner_url(event, asset, platform).map(|url| GemWalletBannerDestination::Url { url })
}

pub fn asset_destination(event: BannerEvent, asset: Option<&Asset>, platform: Platform) -> Option<GemAssetBannerDestination> {
    match event {
        BannerEvent::Stake => Some(GemAssetBannerDestination::Stake),
        BannerEvent::ActivateAsset => Some(GemAssetBannerDestination::Transfer {
            transfer: transfer_rules::account_transfer_data(asset?.clone(), AccountDataType::Activate),
        }),
        BannerEvent::AccountUpgrade => Some(GemAssetBannerDestination::Transfer {
            transfer: transfer_rules::account_transfer_data(asset?.clone(), AccountDataType::Upgrade),
        }),
        BannerEvent::TradePerpetuals => Some(GemAssetBannerDestination::Perpetuals),
        BannerEvent::AccountActivation | BannerEvent::AccountBlockedMultiSignature | BannerEvent::SuspiciousAsset | BannerEvent::Onboarding => banner_url(event, asset, platform).map(|url| GemAssetBannerDestination::Url { url }),
    }
}

fn banner_url(event: BannerEvent, asset: Option<&Asset>, platform: Platform) -> Option<String> {
    match event {
        BannerEvent::AccountActivation => account_activation_fee_url(asset?.id.chain),
        BannerEvent::AccountBlockedMultiSignature => Some(DocsUrl::ExternallyControlledAccount.url_for(platform)),
        BannerEvent::SuspiciousAsset => Some(DocsUrl::TokenVerification.url_for(platform)),
        BannerEvent::Stake | BannerEvent::AccountUpgrade | BannerEvent::ActivateAsset | BannerEvent::TradePerpetuals | BannerEvent::Onboarding => None,
    }
}

fn banner_icon(event: BannerEvent, chain: Option<Chain>) -> Option<GemBannerIcon> {
    match event {
        BannerEvent::Stake => Some(GemBannerIcon::MoneyBag),
        BannerEvent::AccountActivation | BannerEvent::AccountUpgrade | BannerEvent::ActivateAsset => chain.map(|chain| GemBannerIcon::Network { chain }),
        BannerEvent::AccountBlockedMultiSignature => Some(GemBannerIcon::Warning),
        BannerEvent::SuspiciousAsset => Some(GemBannerIcon::Suspicious),
        BannerEvent::Onboarding => Some(GemBannerIcon::Bitcoin),
        BannerEvent::TradePerpetuals => Some(GemBannerIcon::Perpetuals),
    }
}

fn banner_title(event: BannerEvent, asset: Option<&Asset>) -> Option<GemBannerTitle> {
    match event {
        BannerEvent::Stake => Some(GemBannerTitle::Stake { asset_name: asset?.name.clone() }),
        BannerEvent::AccountActivation => Some(GemBannerTitle::AccountActivation),
        BannerEvent::AccountUpgrade => Some(GemBannerTitle::AccountUpgrade),
        BannerEvent::AccountBlockedMultiSignature => Some(GemBannerTitle::Warning),
        BannerEvent::ActivateAsset => Some(GemBannerTitle::ActivateAsset),
        BannerEvent::SuspiciousAsset => Some(GemBannerTitle::SuspiciousAsset),
        BannerEvent::Onboarding => Some(GemBannerTitle::Onboarding),
        BannerEvent::TradePerpetuals => Some(GemBannerTitle::TradePerpetuals),
    }
}

fn banner_description(event: BannerEvent, asset: Option<&Asset>) -> Option<GemBannerDescription> {
    match event {
        BannerEvent::Stake => Some(GemBannerDescription::Stake { asset_symbol: asset?.symbol.clone() }),
        BannerEvent::AccountActivation => {
            let asset = asset?;
            Some(GemBannerDescription::AccountActivation {
                network_name: network_name(asset.id.chain),
                fee: GemFormattedNumber::asset_amount(&num_bigint::BigInt::from(asset.id.chain.account_activation_fee()?), asset, ValueStyle::Auto),
            })
        }
        BannerEvent::AccountUpgrade => Some(GemBannerDescription::AccountUpgrade { network_name: network_name(asset?.id.chain) }),
        BannerEvent::AccountBlockedMultiSignature => Some(GemBannerDescription::ExternallyControlledAccount { network_name: network_name(asset?.id.chain) }),
        BannerEvent::ActivateAsset => {
            let asset = asset?;
            Some(GemBannerDescription::ActivateAsset {
                asset_symbol: asset.symbol.clone(),
                network_name: network_name(asset.id.chain),
            })
        }
        BannerEvent::SuspiciousAsset => Some(GemBannerDescription::SuspiciousAsset),
        BannerEvent::Onboarding => Some(GemBannerDescription::Onboarding),
        BannerEvent::TradePerpetuals => Some(GemBannerDescription::TradePerpetuals),
    }
}

fn network_name(chain: Chain) -> String {
    ChainAsset::from_chain(chain).network_name
}

pub(super) fn visible_banners(stored: Vec<Banner>, context: &GemBannerContext) -> Vec<Banner> {
    let wallet_id = context.wallet.as_ref().map(|wallet| &wallet.id);
    let stored: Vec<Banner> = stored.into_iter().filter(|banner| banner.wallet_id.is_none() || banner.wallet_id.as_ref() == wallet_id).collect();
    let asset_id = context.asset_id();
    let mut banners: Vec<GemBannerItem> = Vec::new();
    for item in extra_banners(asset_id.clone(), &stored).into_iter().chain(stored.iter().map(banner_item)) {
        let applies = match &asset_id {
            Some(asset_id) => item.applies_to_asset(asset_id),
            None => item.applies_to_wallet(),
        };
        if !applies {
            continue;
        }
        if banners.iter().any(|existing| existing.event == item.event) {
            continue;
        }
        if is_visible(item.state) && is_visible_event(item.event, context) {
            banners.push(item);
        }
    }
    banners.sort_by_key(|item| (state_priority(item.state), event_priority(item.event)));
    banners
        .into_iter()
        .map(|item| match stored_banner(&stored, item.event, item.asset_id.as_ref()) {
            Some(banner) => Banner { state: item.state, ..banner.clone() },
            None => context.banner(item),
        })
        .collect()
}

fn stored_banner<'a>(stored: &'a [Banner], event: BannerEvent, asset_id: Option<&AssetId>) -> Option<&'a Banner> {
    stored.iter().find(|banner| banner.event == event && banner.asset.as_ref().map(|asset| &asset.id) == asset_id)
}

fn banner_item(banner: &Banner) -> GemBannerItem {
    GemBannerItem {
        event: banner.event,
        state: banner.state,
        asset_id: banner.asset.as_ref().map(|asset| asset.id.clone()),
    }
}

fn extra_banners(asset_id: Option<AssetId>, stored: &[Banner]) -> Vec<GemBannerItem> {
    let native_chain = asset_id.as_ref().filter(|asset_id| asset_id.is_native()).map(|asset_id| asset_id.chain);
    let account_activation = native_chain.is_some_and(|chain| ACCOUNT_ACTIVATION_CHAINS.contains(&chain)).then_some(BannerEvent::AccountActivation);
    let account_upgrade = native_chain.is_some_and(|chain| ACCOUNT_UPGRADE_CHAINS.contains(&chain)).then_some(BannerEvent::AccountUpgrade);
    account_activation
        .into_iter()
        .chain(account_upgrade)
        .chain([BannerEvent::ActivateAsset, BannerEvent::SuspiciousAsset])
        .map(|event| GemBannerItem {
            event,
            state: extra_state(event, stored_banner(stored, event, asset_id.as_ref())),
            asset_id: asset_id.clone(),
        })
        .collect()
}

fn extra_state(event: BannerEvent, stored: Option<&Banner>) -> BannerState {
    let state = default_state(event);
    match state {
        BannerState::AlwaysActive => state,
        BannerState::Active | BannerState::Cancelled => stored.map_or(state, |banner| banner.state),
    }
}

pub fn closing_key(wallet_id: &WalletId, input_type: &TransactionInputType) -> Option<GemBannerKey> {
    let TransactionInputType::Account {
        asset,
        account_type: AccountDataType::Upgrade,
    } = input_type
    else {
        return None;
    };
    Some(GemBannerKey {
        wallet_id: Some(wallet_id.clone()),
        asset_id: Some(asset.id.clone()),
        event: BannerEvent::AccountUpgrade,
    })
}

fn is_suspicious(context: &GemBannerContext) -> bool {
    context.asset_rank_score.is_some_and(|score| VerificationStatus::from_rank(score) == VerificationStatus::Suspicious)
}

fn state_priority(state: BannerState) -> u8 {
    match state {
        BannerState::AlwaysActive => 0,
        BannerState::Active => 1,
        BannerState::Cancelled => 2,
    }
}

fn event_priority(event: BannerEvent) -> u8 {
    match event {
        BannerEvent::AccountBlockedMultiSignature => 0,
        BannerEvent::AccountActivation => 1,
        BannerEvent::ActivateAsset => 2,
        BannerEvent::SuspiciousAsset => 3,
        BannerEvent::Onboarding => 4,
        BannerEvent::AccountUpgrade => 5,
        BannerEvent::Stake => 6,
        BannerEvent::TradePerpetuals => 7,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::known_assets::TRON_USDT;

    #[test]
    fn test_setup_keys() {
        let keys = setup_keys();
        assert!(keys.iter().all(|key| key.wallet_id.is_none()));
        assert!(keys.iter().any(|key| key.event == BannerEvent::Stake && key.asset_id == Some(AssetId::from_chain(Chain::Cosmos))));
        assert!(!keys.iter().any(|key| key.event == BannerEvent::Stake && key.asset_id == Some(AssetId::from_chain(Chain::Bitcoin))));
        assert_eq!(keys.iter().filter(|key| key.event == BannerEvent::TradePerpetuals).count(), 2);
    }

    #[test]
    fn test_wallet_setup_keys() {
        let mut wallet = Wallet::mock_with_accounts(vec![]);
        assert!(wallet_setup_keys(&wallet).is_empty());

        wallet.source = WalletSource::Create;
        let created: Vec<(BannerEvent, Option<WalletId>)> = wallet_setup_keys(&wallet).into_iter().map(|key| (key.event, key.wallet_id)).collect();
        assert_eq!(created, vec![(BannerEvent::Onboarding, Some(wallet.id))]);
    }

    fn events(banners: &[Banner]) -> Vec<BannerEvent> {
        banners.iter().map(|banner| banner.event).collect()
    }

    #[test]
    fn test_visible_banners_asset_rules() {
        let stake = vec![Banner::mock(BannerEvent::Stake, BannerState::Active)];
        assert_eq!(events(&visible_banners(stake.clone(), &GemBannerContext::mock())), vec![BannerEvent::Stake]);
        let staked = GemBannerContext {
            has_stake_balance: true,
            ..GemBannerContext::mock()
        };
        assert!(visible_banners(stake, &staked).is_empty());

        let inactive = GemBannerContext {
            is_asset_activated: false,
            ..GemBannerContext::mock()
        };
        assert_eq!(events(&visible_banners(vec![], &inactive)), vec![BannerEvent::ActivateAsset]);
        assert!(visible_banners(vec![], &GemBannerContext::mock()).is_empty());

        let suspicious = GemBannerContext {
            asset_rank_score: Some(5),
            ..GemBannerContext::mock()
        };
        assert_eq!(events(&visible_banners(vec![], &suspicious)), vec![BannerEvent::SuspiciousAsset]);

        let unfunded = GemBannerContext {
            asset: Some(Asset::from_chain(Chain::Xrp)),
            ..GemBannerContext::mock()
        };
        assert_eq!(events(&visible_banners(vec![], &unfunded)), vec![BannerEvent::AccountActivation]);
        let funded = GemBannerContext { has_available_balance: true, ..unfunded };
        assert!(visible_banners(vec![], &funded).is_empty());

        let perpetuals = vec![Banner::mock(BannerEvent::TradePerpetuals, BannerState::Active)];
        assert_eq!(events(&visible_banners(perpetuals.clone(), &GemBannerContext::mock())), vec![BannerEvent::TradePerpetuals]);
        let unsupported = GemBannerContext {
            wallet: Some(Wallet::mock_with_chains(&[Chain::Ethereum])),
            ..GemBannerContext::mock()
        };
        assert!(visible_banners(perpetuals.clone(), &unsupported).is_empty());
        let no_wallet = GemBannerContext { wallet: None, ..GemBannerContext::mock() };
        assert!(visible_banners(perpetuals, &no_wallet).is_empty());
    }

    #[test]
    fn test_a_suspicious_asset_warning_cannot_be_closed() {
        let suspicious = GemBannerContext {
            asset_rank_score: Some(5),
            ..GemBannerContext::mock()
        };
        let closed_before = vec![Banner::mock(BannerEvent::SuspiciousAsset, BannerState::Cancelled)];

        for stored in [vec![], closed_before] {
            let rows = suspicious.visible_banners(stored);
            assert_eq!(rows.iter().map(|row| (row.banner.event, row.content.can_close)).collect::<Vec<_>>(), vec![(BannerEvent::SuspiciousAsset, false)]);
        }
    }

    #[test]
    fn test_an_account_activation_warning_cannot_be_closed() {
        for chain in ACCOUNT_ACTIVATION_CHAINS {
            let unfunded = GemBannerContext {
                asset: Some(Asset::from_chain(chain)),
                ..GemBannerContext::mock()
            };
            let stored_before = |state| Banner {
                asset: Some(Asset::from_chain(chain)),
                ..Banner::mock(BannerEvent::AccountActivation, state)
            };

            for stored in [vec![], vec![stored_before(BannerState::Active)], vec![stored_before(BannerState::Cancelled)]] {
                let rows = unfunded.visible_banners(stored);
                assert_eq!(rows.iter().map(|row| (row.banner.event, row.content.can_close)).collect::<Vec<_>>(), vec![(BannerEvent::AccountActivation, false)], "{chain:?}");
            }
        }
    }

    #[test]
    fn test_view_wallets_show_no_signing_banners() {
        let context = GemBannerContext {
            wallet: Some(Wallet {
                wallet_type: WalletType::View,
                ..Wallet::mock()
            }),
            is_asset_activated: false,
            asset_rank_score: Some(5),
            ..GemBannerContext::mock()
        };
        let stored = vec![
            Banner::mock(BannerEvent::Stake, BannerState::Active),
            Banner::mock(BannerEvent::AccountActivation, BannerState::Active),
            Banner::mock(BannerEvent::AccountBlockedMultiSignature, BannerState::AlwaysActive),
        ];

        assert_eq!(events(&visible_banners(stored, &context)), vec![BannerEvent::SuspiciousAsset]);
    }

    #[test]
    fn test_the_wallet_screen_reads_only_the_banners_no_asset_owns() {
        let context = GemBannerContext {
            asset: None,
            is_wallet_empty: true,
            ..GemBannerContext::mock()
        };
        let stored = vec![
            Banner {
                asset: Some(Asset::from_chain(Chain::Ethereum)),
                ..Banner::mock(BannerEvent::Stake, BannerState::Active)
            },
            Banner {
                asset: Some(Asset::from_chain(Chain::Ethereum)),
                ..Banner::mock(BannerEvent::AccountActivation, BannerState::Active)
            },
            Banner {
                asset: Some(Asset::from_chain(Chain::Tron)),
                ..Banner::mock(BannerEvent::AccountBlockedMultiSignature, BannerState::AlwaysActive)
            },
            Banner {
                asset: None,
                ..Banner::mock(BannerEvent::Onboarding, BannerState::Active)
            },
        ];

        assert_eq!(events(&visible_banners(stored, &context)), vec![BannerEvent::AccountBlockedMultiSignature, BannerEvent::Onboarding]);
    }

    #[test]
    fn test_a_wallet_sees_only_its_own_and_shared_banners() {
        let wallet = Wallet::mock_with_id(WalletId::Multicoin("wallet-1".to_string()), &[Chain::Ethereum, Chain::HyperCore]);
        let other = WalletId::Multicoin("wallet-2".to_string());
        let onboarding = |wallet_id: &WalletId, state| Banner {
            wallet_id: Some(wallet_id.clone()),
            asset: None,
            ..Banner::mock(BannerEvent::Onboarding, state)
        };
        let warning = |wallet_id: &WalletId| Banner {
            wallet_id: Some(wallet_id.clone()),
            ..Banner::mock(BannerEvent::AccountBlockedMultiSignature, BannerState::AlwaysActive)
        };
        let stake = Banner::mock(BannerEvent::Stake, BannerState::Active);
        let stored = vec![onboarding(&other, BannerState::Cancelled), onboarding(&wallet.id, BannerState::Active), warning(&other), stake.clone()];

        assert_eq!(visible_banners(stored.clone(), &GemBannerContext::wallet(wallet.clone(), true)), vec![onboarding(&wallet.id, BannerState::Active)]);

        let asset = GemBannerContext {
            wallet: Some(wallet),
            ..GemBannerContext::mock()
        };
        assert_eq!(visible_banners(stored.clone(), &asset), vec![stake]);

        let no_wallet = GemBannerContext {
            wallet: None,
            asset: None,
            is_wallet_empty: true,
            ..GemBannerContext::mock()
        };
        assert!(visible_banners(stored, &no_wallet).is_empty());
    }

    #[test]
    fn test_externally_controlled_warning_for_every_signing_wallet_type_and_scene() {
        let tron = Asset::from_chain(Chain::Tron);
        let token = TRON_USDT.clone();
        let warning = Banner {
            asset: Some(tron.clone()),
            ..Banner::mock(BannerEvent::AccountBlockedMultiSignature, BannerState::AlwaysActive)
        };
        for wallet_type in [WalletType::Multicoin, WalletType::Single, WalletType::PrivateKey, WalletType::View] {
            for asset in [None, Some(tron.clone()), Some(token.clone())] {
                let context = GemBannerContext {
                    wallet: Some(Wallet { wallet_type, ..Wallet::mock() }),
                    asset,
                    ..GemBannerContext::mock()
                };
                let expected = if wallet_type == WalletType::View { vec![] } else { vec![warning.clone()] };
                assert_eq!(visible_banners(vec![warning.clone()], &context), expected, "{wallet_type:?}");
            }
        }
    }

    #[test]
    fn test_asset_scope_is_filtered_before_deduplication() {
        let token = Asset::mock_ethereum_usdc();
        let context = GemBannerContext {
            asset: Some(token.clone()),
            ..GemBannerContext::mock()
        };
        let warning = Banner::mock(BannerEvent::AccountBlockedMultiSignature, BannerState::AlwaysActive);
        let token_stake = Banner {
            asset: Some(token),
            ..Banner::mock(BannerEvent::Stake, BannerState::Active)
        };
        let stored = vec![
            Banner {
                asset: Some(Asset::from_chain(Chain::Tron)),
                ..warning.clone()
            },
            Banner::mock(BannerEvent::Stake, BannerState::Active),
            Banner::mock(BannerEvent::AccountActivation, BannerState::Active),
            Banner::mock(BannerEvent::TradePerpetuals, BannerState::Active),
            Banner::mock(BannerEvent::Onboarding, BannerState::Active),
            warning.clone(),
            token_stake.clone(),
            token_stake.clone(),
        ];
        assert_eq!(visible_banners(stored, &context), vec![warning, token_stake]);
    }

    #[test]
    fn test_asset_scope_excludes_warnings_without_an_asset_or_with_cancelled_state() {
        let stored = vec![
            Banner {
                asset: None,
                ..Banner::mock(BannerEvent::AccountBlockedMultiSignature, BannerState::AlwaysActive)
            },
            Banner::mock(BannerEvent::AccountBlockedMultiSignature, BannerState::Cancelled),
        ];
        assert!(visible_banners(stored, &GemBannerContext::mock()).is_empty());
    }

    #[test]
    fn test_visible_banners_order_and_wallet_rules() {
        let stored = vec![Banner::mock(BannerEvent::Stake, BannerState::Active), Banner::mock(BannerEvent::AccountActivation, BannerState::AlwaysActive)];
        let suspicious = GemBannerContext {
            asset_rank_score: Some(5),
            ..GemBannerContext::mock()
        };
        let banners = visible_banners(stored, &suspicious);
        assert_eq!(events(&banners), vec![BannerEvent::AccountActivation, BannerEvent::SuspiciousAsset, BannerEvent::Stake]);
        assert_eq!(banners[0].state, BannerState::AlwaysActive);
        assert_eq!(banners[2].state, BannerState::Active);

        let wallet = vec![Banner::mock(BannerEvent::Onboarding, BannerState::AlwaysActive)];
        let without_asset = GemBannerContext { asset: None, ..GemBannerContext::mock() };
        assert!(visible_banners(wallet.clone(), &without_asset).is_empty());
        let empty = GemBannerContext { is_wallet_empty: true, ..without_asset };
        assert_eq!(events(&visible_banners(wallet, &empty)), vec![BannerEvent::Onboarding]);
    }

    #[test]
    fn test_state_and_event_policies() {
        assert!(is_visible(BannerState::Active));
        assert!(is_visible(BannerState::AlwaysActive));
        assert!(!is_visible(BannerState::Cancelled));
        assert_eq!(default_state(BannerEvent::ActivateAsset), BannerState::AlwaysActive);
        assert_eq!(default_state(BannerEvent::Stake), BannerState::Active);
    }

    #[test]
    fn test_banner_content_names_the_asset_field_per_line() {
        let ethereum = Asset::from_chain(Chain::Ethereum);
        let stake = banner_content(BannerEvent::Stake, Some(&ethereum), BannerState::Active);
        assert_eq!(stake.title, Some(GemBannerTitle::Stake { asset_name: "Ethereum".to_string() }));
        assert_eq!(stake.description, Some(GemBannerDescription::Stake { asset_symbol: "ETH".to_string() }));

        let arbitrum = Asset::from_chain(Chain::Arbitrum);
        assert_eq!(arbitrum.name, "Arbitrum ETH");
        assert_eq!(
            banner_content(BannerEvent::AccountBlockedMultiSignature, Some(&arbitrum), BannerState::Active).description,
            Some(GemBannerDescription::ExternallyControlledAccount { network_name: "Arbitrum".to_string() })
        );

        let usdc = Asset::mock_ethereum_usdc();
        assert_eq!(
            banner_content(BannerEvent::ActivateAsset, Some(&usdc), BannerState::Active).description,
            Some(GemBannerDescription::ActivateAsset {
                asset_symbol: "USDC".to_string(),
                network_name: "Ethereum".to_string(),
            })
        );

        let without_asset = banner_content(BannerEvent::Stake, None, BannerState::Active);
        assert_eq!(without_asset.title, None);
        assert_eq!(without_asset.description, None);
    }

    #[test]
    fn test_banner_content_names_its_layout_its_buttons_and_whether_it_closes() {
        let ethereum = Asset::from_chain(Chain::Ethereum);
        let onboarding = banner_content(BannerEvent::Onboarding, None, BannerState::Active);
        let stake = banner_content(BannerEvent::Stake, Some(&ethereum), BannerState::Active);

        assert_eq!(onboarding.style, GemBannerStyle::Welcome);
        assert_eq!(onboarding.buttons, vec![GemBannerButton::Buy, GemBannerButton::Receive]);
        assert_eq!(stake.style, GemBannerStyle::List);
        assert!(stake.buttons.is_empty(), "a list banner is its own action");

        assert!(stake.can_close);
        assert!(!banner_content(BannerEvent::Stake, Some(&ethereum), BannerState::AlwaysActive).can_close, "a banner that is always active cannot be dismissed");
    }

    #[test]
    fn test_banner_content_drops_the_activation_description_without_a_fee() {
        let xrp = Asset::from_chain(Chain::Xrp);
        assert_eq!(
            banner_content(BannerEvent::AccountActivation, Some(&xrp), BannerState::Active).description,
            Some(GemBannerDescription::AccountActivation {
                network_name: "XRP".to_string(),
                fee: GemFormattedNumber::asset_amount(&num_bigint::BigInt::from(1_000_000), &xrp, ValueStyle::Auto),
            })
        );

        let ethereum = Asset::from_chain(Chain::Ethereum);
        assert_eq!(ethereum.id.chain.account_activation_fee(), None);
        let without_fee = banner_content(BannerEvent::AccountActivation, Some(&ethereum), BannerState::Active);
        assert_eq!(without_fee.description, None);
        assert_eq!(asset_link(BannerEvent::AccountActivation, &ethereum), None);
        assert_eq!(asset_link(BannerEvent::AccountActivation, &xrp), account_activation_fee_url(Chain::Xrp));
        assert_eq!(
            asset_link(BannerEvent::SuspiciousAsset, &ethereum),
            Some(DocsUrl::TokenVerification.url_for(Platform::IOS)),
            "a docs link carries the app's source"
        );
        assert_eq!(without_fee.title, Some(GemBannerTitle::AccountActivation));
    }

    fn asset_destination_kind(destination: Option<GemAssetBannerDestination>) -> &'static str {
        match destination {
            None => "none",
            Some(GemAssetBannerDestination::Stake) => "stake",
            Some(GemAssetBannerDestination::Transfer { .. }) => "transfer",
            Some(GemAssetBannerDestination::Perpetuals) => "perpetuals",
            Some(GemAssetBannerDestination::Url { .. }) => "url",
        }
    }

    fn wallet_destination_kind(destination: Option<GemWalletBannerDestination>) -> &'static str {
        match destination {
            None => "none",
            Some(GemWalletBannerDestination::Url { .. }) => "url",
        }
    }

    fn asset_link(event: BannerEvent, asset: &Asset) -> Option<String> {
        match asset_destination(event, Some(asset), Platform::IOS)? {
            GemAssetBannerDestination::Url { url } => Some(url),
            GemAssetBannerDestination::Stake | GemAssetBannerDestination::Transfer { .. } | GemAssetBannerDestination::Perpetuals => None,
        }
    }

    #[test]
    fn test_each_screen_gets_only_the_destinations_it_opens() {
        let usdc = Asset::mock_ethereum_usdc();
        let xrp = Asset::from_chain(Chain::Xrp);
        let near = Asset::from_chain(Chain::Near);
        let asset_kind = |event, asset| asset_destination_kind(asset_destination(event, Some(asset), Platform::IOS));
        let wallet_kind = |event, asset| wallet_destination_kind(wallet_destination(event, asset, Platform::IOS));

        assert_eq!(asset_kind(BannerEvent::Stake, &usdc), "stake");
        assert_eq!(asset_kind(BannerEvent::ActivateAsset, &usdc), "transfer");
        assert_eq!(asset_kind(BannerEvent::AccountUpgrade, &near), "transfer");
        assert_eq!(asset_kind(BannerEvent::TradePerpetuals, &usdc), "perpetuals");
        assert_eq!(asset_kind(BannerEvent::AccountBlockedMultiSignature, &usdc), "url");
        assert_eq!(asset_kind(BannerEvent::SuspiciousAsset, &usdc), "url");
        assert_eq!(asset_kind(BannerEvent::AccountActivation, &xrp), "url");
        assert_eq!(asset_kind(BannerEvent::Onboarding, &usdc), "none");
        assert_eq!(asset_destination_kind(asset_destination(BannerEvent::ActivateAsset, None, Platform::IOS)), "none");

        assert_eq!(wallet_kind(BannerEvent::AccountBlockedMultiSignature, Some(&usdc)), "url");
        assert_eq!(wallet_kind(BannerEvent::Onboarding, None), "none");
        for event in [BannerEvent::Stake, BannerEvent::ActivateAsset, BannerEvent::AccountUpgrade, BannerEvent::TradePerpetuals] {
            assert_eq!(wallet_kind(event, Some(&usdc)), "none", "the wallet screen cannot open {event:?}");
        }
    }

    #[test]
    fn test_account_banners_carry_their_account_transfer() {
        let usdc = Asset::mock_ethereum_usdc();
        let near = Asset::from_chain(Chain::Near);
        for (event, asset, expected) in [(BannerEvent::ActivateAsset, &usdc, AccountDataType::Activate), (BannerEvent::AccountUpgrade, &near, AccountDataType::Upgrade)] {
            let Some(GemAssetBannerDestination::Transfer { transfer }) = asset_destination(event, Some(asset), Platform::IOS) else {
                panic!("{event:?} must carry its transfer");
            };
            let TransactionInputType::Account { asset: transfer_asset, account_type } = &transfer.input_type else {
                panic!("{event:?} must build an account transfer");
            };

            assert_eq!(transfer_asset.id, asset.id);
            assert_eq!(account_type, &expected);
            assert!(transfer.recipient.address.is_empty());
            assert_eq!(transfer.value, GemBigInt::from(0));
            assert!(!transfer.use_max_amount);
        }
    }

    #[test]
    fn test_account_upgrade_banner_shows_on_a_near_account_with_balance_until_closed() {
        let near_account = GemBannerContext {
            asset: Some(Asset::from_chain(Chain::Near)),
            has_available_balance: true,
            ..GemBannerContext::mock()
        };
        let rows = near_account.visible_banners(vec![]);
        assert_eq!(rows.iter().map(|row| (row.banner.event, row.content.can_close)).collect::<Vec<_>>(), vec![(BannerEvent::AccountUpgrade, true)]);
        assert_eq!(rows[0].content.icon, Some(GemBannerIcon::Network { chain: Chain::Near }));
        assert_eq!(rows[0].content.title, Some(GemBannerTitle::AccountUpgrade));
        assert_eq!(rows[0].content.description, Some(GemBannerDescription::AccountUpgrade { network_name: "Near".to_string() }));

        let cancelled_banner = Banner {
            asset: Some(Asset::from_chain(Chain::Near)),
            ..Banner::mock(BannerEvent::AccountUpgrade, BannerState::Cancelled)
        };
        assert!(visible_banners(vec![cancelled_banner], &near_account).is_empty());

        let empty_account = GemBannerContext {
            has_available_balance: false,
            ..near_account.clone()
        };
        assert!(visible_banners(vec![], &empty_account).is_empty());

        for wallet_type in [WalletType::PrivateKey, WalletType::View] {
            let without_recovery_phrase = GemBannerContext {
                wallet: Some(Wallet { wallet_type, ..Wallet::mock() }),
                ..near_account.clone()
            };
            assert!(visible_banners(vec![], &without_recovery_phrase).is_empty());
        }

        let token = GemBannerContext {
            asset: Some(Asset::mock_ethereum_usdc()),
            ..near_account
        };
        assert!(visible_banners(vec![], &token).is_empty());
    }

    #[test]
    fn test_closing_key_belongs_only_to_an_account_upgrade() {
        let wallet_id = WalletId::Multicoin("wallet-1".to_string());
        let near = Asset::from_chain(Chain::Near);
        let input = |account_type| TransactionInputType::Account { asset: near.clone(), account_type };

        assert_eq!(
            closing_key(&wallet_id, &input(AccountDataType::Upgrade)),
            Some(GemBannerKey {
                wallet_id: Some(wallet_id.clone()),
                asset_id: Some(near.id.clone()),
                event: BannerEvent::AccountUpgrade,
            })
        );
        assert_eq!(closing_key(&wallet_id, &input(AccountDataType::Activate)), None);
    }

    #[test]
    fn test_banner_icon_per_event() {
        let stellar = Asset::from_chain(Chain::Stellar);
        let icon = |event| banner_content(event, Some(&stellar), BannerState::Active).icon;
        assert_eq!(icon(BannerEvent::Stake), Some(GemBannerIcon::MoneyBag));
        assert_eq!(icon(BannerEvent::AccountActivation), Some(GemBannerIcon::Network { chain: Chain::Stellar }));
        assert_eq!(icon(BannerEvent::AccountUpgrade), Some(GemBannerIcon::Network { chain: Chain::Stellar }));
        assert_eq!(icon(BannerEvent::ActivateAsset), Some(GemBannerIcon::Network { chain: Chain::Stellar }));
        assert_eq!(icon(BannerEvent::AccountBlockedMultiSignature), Some(GemBannerIcon::Warning));
        assert_eq!(icon(BannerEvent::SuspiciousAsset), Some(GemBannerIcon::Suspicious));
        assert_eq!(icon(BannerEvent::Onboarding), Some(GemBannerIcon::Bitcoin));
        assert_eq!(icon(BannerEvent::TradePerpetuals), Some(GemBannerIcon::Perpetuals));
        assert_eq!(banner_content(BannerEvent::AccountActivation, None, BannerState::Active).icon, None);
    }
}
