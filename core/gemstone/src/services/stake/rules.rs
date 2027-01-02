use std::collections::{HashMap, HashSet};

use crate::services::assets::icon::asset_icon;
use crate::services::assets::model::{GemRowText, GemValueHeader, GemValueHeaderIcon};
use crate::services::collections::{stale, unique};

use gem_crypto::random;
use num_bigint::{BigInt, BigUint};
use primitives::Platform;
use primitives::chain_config::RewardsClaim;
use primitives::{
    AddressFormatStyle, AddressFormatter, AddressType, Asset, BlockExplorerLink, Chain, Currency, Delegation, DelegationBase, DelegationState, DelegationValidator, EarnType, RedelegateData, Resource, StakeChain, StakeProviderType,
    StakeType, VerificationStatus, WalletType, YieldProvider,
};
use primitives::{AddressName, DateTime, OptionStringExt};
use std::str::FromStr;

use super::model::{
    GemDelegationAction, GemDelegationActionItem, GemDelegationActionTarget, GemDelegationDestination, GemDelegationDetails, GemDelegationListRow, GemDelegationStatus, GemEarnInput, GemEarnSection, GemEarnView, GemStakeAction,
    GemStakeActionItem, GemStakeActionKind, GemStakeAmountInput, GemStakeAmountSelection, GemStakeDelegationItem, GemStakeDestination, GemStakeInput, GemStakeSection, GemStakeViewState, GemValidatorRow,
};
use crate::config::image::GemImage;
use crate::config::stake::EARN_OFFERED;
use crate::duration_formatter::{GemDurationPart, countdown_parts, day_parts};
use crate::formatted_number::{GemFormattedNumber, GemValueTone};
use crate::models::copy::address_copy;
use crate::models::custom_types::GemBigUint;
use crate::models::list::{GemGroup, GemGroupList, GemInfoTopic, GemListItem, GemListRow, GemListRowTitle, GemListSectionTitle, GemRowMenuItem};
use crate::models::state::{GemListPhase, GemLoadState};
use crate::percentage::GemPercentageStyle;
use crate::precision::GemCurrencyStyle;
use crate::services::amount::model::GemAmountRequest;
use crate::services::balance::{GemAssetBalance, GemBalanceRow};
use crate::services::empty_state::{GemEmptyStateKind, empty_state};
use crate::services::localization::GemLocalizedText;
use crate::services::transfer::rules as transfer_rules;
use number_formatter::{BigNumberFormatter, ValueStyle};

use crate::config::chain::account_activation_fee_url;
use crate::config::docs::DocsUrl;
use crate::config::validators::get_validators;

fn delegation_destination(wallet_type: WalletType, asset: Asset, delegation: Delegation) -> GemDelegationDestination {
    if wallet_type == WalletType::View || delegation.base.state != DelegationState::AwaitingWithdrawal {
        return GemDelegationDestination::Details;
    }
    delegation_action_destination(asset, delegation, GemDelegationAction::Withdraw, &[]).unwrap_or(GemDelegationDestination::Details)
}

fn delegation_action_destination(asset: Asset, delegation: Delegation, action: GemDelegationAction, validators: &[DelegationValidator]) -> Option<GemDelegationDestination> {
    let value = BigInt::from(delegation.base.balance.clone());
    let stake = |asset, input| GemDelegationDestination::Amount {
        asset,
        request: GemAmountRequest::Stake { input },
    };
    let earn = |asset, earn_type| GemDelegationDestination::Amount {
        asset,
        request: GemAmountRequest::Earn { earn_type },
    };
    let confirm = move |asset, stake_type| GemDelegationDestination::Confirm {
        transfer: transfer_rules::stake_transfer_data(asset, stake_type, value, false),
    };
    let destination = match action {
        GemDelegationAction::Stake => stake(asset, GemStakeAmountInput::Stake { validator: delegation.validator }),
        GemDelegationAction::Redelegate => {
            let validator = recommended_validator(asset.chain(), redelegate_validators(validators, &delegation))?;
            stake(asset, GemStakeAmountInput::Redelegate { delegation, validator })
        }
        GemDelegationAction::Unstake if can_change_amount_on_unstake(asset.chain()) => stake(asset, GemStakeAmountInput::Unstake { delegation }),
        GemDelegationAction::Unstake => confirm(asset, StakeType::Unstake(delegation)),
        GemDelegationAction::Withdraw => match delegation.validator.provider_type {
            StakeProviderType::Stake => confirm(asset, StakeType::Withdraw(delegation)),
            StakeProviderType::Earn => earn(asset, EarnType::Withdraw(delegation)),
        },
        GemDelegationAction::Deposit => earn(asset, EarnType::Deposit(delegation.validator)),
    };
    Some(destination)
}

fn requires_staking_feature(input: &GemStakeAmountInput) -> bool {
    match input {
        GemStakeAmountInput::Stake { .. } => true,
        GemStakeAmountInput::Redelegate { .. }
        | GemStakeAmountInput::Unstake { .. }
        | GemStakeAmountInput::Withdraw { .. }
        | GemStakeAmountInput::Rewards { .. }
        | GemStakeAmountInput::Freeze { .. }
        | GemStakeAmountInput::Unfreeze { .. } => false,
    }
}

fn delegation_action_target(action: GemDelegationAction, delegation: &DelegationBase, destination: GemDelegationDestination, unavailable_topic: Option<&GemInfoTopic>, now: DateTime) -> GemDelegationActionTarget {
    if action == GemDelegationAction::Unstake
        && let Some(remaining) = lockup_remaining(delegation, now)
    {
        return GemDelegationActionTarget::Info {
            topic: GemInfoTopic::StakeLockup { chain: delegation.asset_id.chain, remaining },
        };
    }
    match (&destination, unavailable_topic) {
        (
            GemDelegationDestination::Amount {
                request: GemAmountRequest::Stake { input }, ..
            },
            Some(topic),
        ) if requires_staking_feature(input) => GemDelegationActionTarget::Info { topic: topic.clone() },
        (GemDelegationDestination::Details | GemDelegationDestination::Confirm { .. } | GemDelegationDestination::Amount { .. }, _) => GemDelegationActionTarget::Open { destination },
    }
}

fn delegation_actions(wallet_type: WalletType, delegation: &Delegation) -> Vec<GemDelegationAction> {
    if wallet_type == WalletType::View {
        return vec![];
    }
    let state = delegation.base.state;
    match delegation.validator.provider_type {
        StakeProviderType::Stake => {
            let Some(config) = delegation.base.asset_id.chain.stake_config() else {
                return vec![];
            };
            let redelegate = (config.can_redelegate && (!config.redelegate_requires_minimum || delegation.base.balance >= BigUint::from(config.min_stake_amount))).then_some(GemDelegationAction::Redelegate);
            match state {
                DelegationState::Active if config.can_redelegate => [GemDelegationAction::Stake, GemDelegationAction::Unstake].into_iter().chain(redelegate).collect(),
                DelegationState::Active => vec![GemDelegationAction::Unstake],
                DelegationState::Inactive => [GemDelegationAction::Unstake].into_iter().chain(redelegate).collect(),
                DelegationState::AwaitingWithdrawal if config.can_withdraw => vec![GemDelegationAction::Withdraw],
                DelegationState::AwaitingWithdrawal | DelegationState::Pending | DelegationState::Activating | DelegationState::Deactivating => vec![],
            }
        }
        StakeProviderType::Earn => match state {
            DelegationState::Active => vec![GemDelegationAction::Deposit, GemDelegationAction::Withdraw],
            DelegationState::Inactive => vec![GemDelegationAction::Withdraw],
            DelegationState::Pending | DelegationState::Activating | DelegationState::Deactivating | DelegationState::AwaitingWithdrawal => vec![],
        },
    }
}

fn earn_apr(providers: &[DelegationValidator], asset_apr: Option<f64>) -> f64 {
    providers.first().map(|provider| provider.apr).filter(|apr| *apr > 0.0).or(asset_apr).unwrap_or_default()
}

pub fn earn_apr_row(providers: &[DelegationValidator], asset_apr: Option<f64>) -> GemListRow {
    let apr = earn_apr(providers, asset_apr);
    match apr > 0.0 {
        true => GemListRow::Amount {
            title: GemListRowTitle::StakeApr,
            amount: GemFormattedNumber::percentage(apr, GemPercentageStyle::Unsigned).toned(),
            info: None,
        },
        false => GemListRow::Text {
            title: GemListRowTitle::StakeApr,
            value: String::new(),
        },
    }
}

pub fn can_claim_rewards(wallet_type: WalletType, delegation: &Delegation) -> bool {
    let Some(config) = delegation.base.asset_id.chain.stake_config() else {
        return false;
    };
    wallet_type != WalletType::View && config.rewards_claim.is_some() && shows_rewards(&delegation.base)
}

fn validator_display_name(validator: &DelegationValidator) -> String {
    if validator.name.is_empty() {
        return AddressFormatter::format(&validator.id, Some(validator.chain), AddressFormatStyle::Short);
    }
    validator.name.clone()
}

pub fn validator_row(validator: &DelegationValidator) -> GemValidatorRow {
    let name = validator_display_name(validator);
    let provider = match validator.provider_type {
        StakeProviderType::Earn => YieldProvider::from_str(&validator.id).ok(),
        StakeProviderType::Stake => None,
    };
    GemValidatorRow {
        image_url: GemImage::Validator {
            chain: validator.chain,
            validator_id: validator.id.clone(),
        }
        .url(),
        placeholder: name.chars().next().map(String::from).unwrap_or_default(),
        name,
        provider,
        apr: GemLocalizedText::Apr {
            value: (validator.apr > 0.0).then(|| GemFormattedNumber::percentage(validator.apr, GemPercentageStyle::Unsigned)),
        },
        validator: validator.clone(),
        menu: vec![],
    }
}

pub fn validator_explorer_address(validator: &DelegationValidator) -> Option<String> {
    match validator.provider_type {
        StakeProviderType::Stake if !DelegationValidator::is_system_id(&validator.id) => Some(validator.id.clone()),
        StakeProviderType::Stake | StakeProviderType::Earn => None,
    }
}

pub fn validator_menu(validator: &DelegationValidator, explorer: Option<BlockExplorerLink>) -> Vec<GemRowMenuItem> {
    explorer
        .map(|explorer| {
            vec![
                GemRowMenuItem::Copy {
                    copy: address_copy(validator.chain, validator.id.clone()),
                },
                GemRowMenuItem::view_on(&explorer),
            ]
        })
        .unwrap_or_default()
}

fn delegation_status(delegation: &Delegation) -> GemDelegationStatus {
    let state = match delegation.base.state {
        DelegationState::Active if !delegation.validator.is_active => DelegationState::Inactive,
        state => state,
    };
    GemDelegationStatus { state, tone: delegation_tone(state) }
}

fn delegation_tone(state: DelegationState) -> GemValueTone {
    match state {
        DelegationState::Active => GemValueTone::Positive,
        DelegationState::Pending | DelegationState::Activating | DelegationState::Deactivating => GemValueTone::Warning,
        DelegationState::Inactive | DelegationState::AwaitingWithdrawal => GemValueTone::Negative,
    }
}

fn completion_title(delegation: &Delegation) -> Option<GemListRowTitle> {
    match delegation.validator.provider_type {
        StakeProviderType::Earn => None,
        StakeProviderType::Stake => match delegation.base.state {
            DelegationState::Activating => Some(GemListRowTitle::ActiveIn),
            DelegationState::Pending | DelegationState::Deactivating | DelegationState::AwaitingWithdrawal => Some(GemListRowTitle::AvailableIn),
            DelegationState::Active | DelegationState::Inactive => None,
        },
    }
}

fn lockup_remaining(delegation: &DelegationBase, now: DateTime) -> Option<Vec<GemDurationPart>> {
    remaining_parts(delegation.completion_date.filter(|_| delegation.state == DelegationState::Active)?, now)
}

#[allow(clippy::too_many_arguments)]
pub fn delegation_details(
    wallet_type: WalletType,
    delegation: &Delegation,
    asset: &Asset,
    price: Option<f64>,
    currency: Currency,
    rows: Vec<GemListRow>,
    validators: &[DelegationValidator],
    unavailable_topic: Option<&GemInfoTopic>,
    now: DateTime,
) -> GemDelegationDetails {
    let amount = |value: &BigUint| GemFormattedNumber::asset_amount(&BigInt::from(value.clone()), asset, ValueStyle::Auto);
    let fiat = |value: &BigUint| crate::services::assets::rules::fiat_amount_of(asset, value, price, currency.clone(), GemCurrencyStyle::Currency);
    let shows_rewards = shows_rewards(&delegation.base);

    let header = delegation_list_row(delegation, asset, price, currency.clone());
    GemDelegationDetails {
        title: GemLocalizedText::StakeProvider {
            provider: delegation.validator.provider_type,
        },
        icon: asset_icon(&asset.id),
        value_header: GemValueHeader {
            icon: Some(GemValueHeaderIcon::Image {
                url: header.validator.image_url.clone(),
                placeholder: Some(header.validator.placeholder.clone()),
            }),
            title: GemLocalizedText::Number { number: amount(&delegation.base.balance) },
            subtitle: fiat(&delegation.base.balance).map(GemRowText::neutral_number),
            subtitle_icon: None,
            actions: None,
        },
        header,
        actions: delegation_actions(wallet_type, delegation)
            .into_iter()
            .filter_map(|action| {
                delegation_action_destination(asset.clone(), delegation.clone(), action, validators).map(|destination| GemDelegationActionItem {
                    action,
                    target: delegation_action_target(action, &delegation.base, destination, unavailable_topic, now),
                })
            })
            .collect(),
        rewards: shows_rewards.then(|| amount(&delegation.base.rewards)),
        rewards_fiat: shows_rewards.then(|| fiat(&delegation.base.rewards)).flatten(),
        claim: can_claim_rewards(wallet_type, delegation).then(|| {
            crate::services::transfer::rules::stake_transfer_data(
                asset.clone(),
                StakeType::Rewards(vec![delegation.validator.clone()]),
                crate::models::custom_types::GemBigInt::from(BigInt::from(delegation.base.rewards.clone())),
                false,
            )
        }),
        rows,
    }
}

pub fn delegation_list_row(delegation: &Delegation, asset: &Asset, price: Option<f64>, currency: Currency) -> GemDelegationListRow {
    let amount = |value: &BigUint| GemFormattedNumber::asset_amount(&BigInt::from(value.clone()), asset, ValueStyle::Short);
    let fiat = |value: &BigUint| crate::services::assets::rules::fiat_amount_of(asset, value, price, currency.clone(), GemCurrencyStyle::Short);
    let shows_rewards = shows_rewards(&delegation.base);

    GemDelegationListRow {
        validator: validator_row(&delegation.validator),
        status: delegation_status(delegation),
        balance: GemFormattedNumber {
            tone: balance_tone(&delegation.base.balance),
            ..amount(&delegation.base.balance)
        },
        fiat: fiat(&delegation.base.balance),
        rewards: shows_rewards.then(|| amount(&delegation.base.rewards)),
        rewards_fiat: shows_rewards.then(|| fiat(&delegation.base.rewards)).flatten(),
    }
}

fn balance_tone(balance: &BigUint) -> GemValueTone {
    match *balance > BigUint::ZERO {
        true => GemValueTone::Plain,
        false => GemValueTone::Neutral,
    }
}

pub fn shows_rewards(delegation: &DelegationBase) -> bool {
    match delegation.state {
        DelegationState::Active | DelegationState::Inactive => delegation.rewards > BigUint::ZERO,
        DelegationState::Pending | DelegationState::Activating | DelegationState::Deactivating | DelegationState::AwaitingWithdrawal => false,
    }
}

fn requires_frozen_balance(chain: Chain, frozen_value: &BigUint) -> bool {
    uses_freeze(chain) && *frozen_value == BigUint::ZERO
}

fn can_claim_stake_rewards(chain: Chain, rewards: &BigUint) -> bool {
    chain.stake_config().is_some_and(|config| config.rewards_claim.is_some()) && *rewards > BigUint::ZERO
}

pub fn stake_view_state(input: GemStakeInput, platform: Platform, unavailable_topic: Option<&GemInfoTopic>, now: DateTime) -> GemStakeViewState {
    let GemStakeInput {
        wallet_type,
        asset_data,
        currency,
        validators,
        delegations,
        state,
    } = input;
    let asset = &asset_data.asset;
    let chain = asset.chain();
    let price = asset_data.price.as_ref().map(|price| price.price);
    let validators = selectable_validators(validators);
    let delegations = sorted_delegations(delegations);
    let actions = stake_actions(wallet_type, chain, &validators, &GemAssetBalance::from(&asset_data), &delegations, unavailable_topic, now);
    GemStakeViewState {
        asset: crate::services::assets::rules::asset_text(asset),
        sections: stake_sections(uses_freeze(chain), !actions.is_empty(), !delegations.is_empty()),
        info_rows: stake_info_rows(asset, asset_data.metadata.staking_apr),
        resource_rows: crate::services::balance::rules::balance_resource_rows(asset_data.balance.metadata.clone()),
        delegations_phase: GemListPhase::once_loaded(state, !delegations.is_empty(), empty_state(GemEmptyStateKind::Stake)),
        delegations: delegations
            .into_iter()
            .map(|delegation| GemStakeDelegationItem {
                id: delegation.base.id(),
                row: delegation_list_row(&delegation, asset, price, currency.clone()),
                destination: delegation_destination(wallet_type, asset.clone(), delegation.clone()),
                delegation,
            })
            .collect(),
        actions,
        docs_url: StakeChain::from_chain(chain).map(|chain| DocsUrl::Staking(chain).url_for(platform)),
    }
}

fn stake_sections(uses_freeze: bool, has_actions: bool, has_delegations: bool) -> Vec<GemStakeSection> {
    [
        has_actions.then_some(GemStakeSection::Manage),
        uses_freeze.then_some(GemStakeSection::Resources),
        has_delegations.then_some(GemStakeSection::Delegations),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn stake_info_rows(asset: &Asset, staking_apr: Option<f64>) -> Vec<GemListRow> {
    let chain = asset.chain();
    let minimum = min_stake_amount(chain);
    [
        staking_apr.filter(|apr| *apr != 0.0).map(|apr| GemListRow::Amount {
            title: GemListRowTitle::StakeApr,
            amount: GemFormattedNumber::percentage(apr, GemPercentageStyle::Unsigned).toned(),
            info: Some(GemInfoTopic::StakeApr { chain }),
        }),
        lock_time_parts(chain).map(|parts| GemListRow::Duration {
            title: GemListRowTitle::LockTime,
            parts,
            info: Some(GemInfoTopic::StakeLockTime { chain }),
            estimate: false,
        }),
        (minimum > BigInt::ZERO).then(|| BigNumberFormatter::f64_value(&minimum, asset.decimals)).map(|value| GemListRow::Amount {
            title: GemListRowTitle::MinimumAmount,
            amount: GemFormattedNumber::amount(value, Some(asset.symbol.clone()), ValueStyle::Auto),
            info: None,
        }),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn delegation_rows(delegation: &Delegation, now: DateTime) -> Vec<GemListRow> {
    let validator = &delegation.validator;
    let status = delegation_status(delegation);
    [
        Some(provider_row(validator)),
        (validator.apr != 0.0).then(|| {
            let apr = GemFormattedNumber::percentage(validator.apr, GemPercentageStyle::Unsigned);
            GemListRow::Amount {
                title: GemListRowTitle::StakeApr,
                amount: if validator.is_active { apr.toned() } else { apr },
                info: None,
            }
        }),
        Some(GemListRow::Label {
            title: GemListRowTitle::Status,
            text: GemLocalizedText::DelegationState { state: status.state },
            tone: status.tone,
            info: (status.state == DelegationState::Activating).then_some(GemInfoTopic::StakeActivating { chain: delegation.base.asset_id.chain }),
            progress: false,
        }),
        completion_title(delegation)
            .zip(completion_countdown_parts(delegation, now))
            .map(|(title, parts)| GemListRow::Duration { title, parts, info: None, estimate: false }),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn provider_row(validator: &DelegationValidator) -> GemListRow {
    let title = match validator.provider_type {
        StakeProviderType::Stake => GemListRowTitle::Validator,
        StakeProviderType::Earn => GemListRowTitle::Provider,
    };
    GemListRow::Provider {
        title,
        name: validator_display_name(validator),
        contract: (!validator.id.is_empty() && !DelegationValidator::is_system_id(&validator.id)).then(|| validator.id.clone()),
    }
}

fn sorted_delegations(mut delegations: Vec<Delegation>) -> Vec<Delegation> {
    delegations.sort_by(|a, b| b.base.balance.cmp(&a.base.balance));
    delegations
}

pub fn positions(delegations: Vec<Delegation>) -> Vec<Delegation> {
    delegations.into_iter().filter(|delegation| delegation.base.balance > BigUint::ZERO).collect()
}

fn lock_time_seconds(chain: Chain) -> u64 {
    chain.stake_config().map(|config| config.lock_time).unwrap_or_default()
}

fn lock_time_parts(chain: Chain) -> Option<Vec<GemDurationPart>> {
    day_parts(lock_time_seconds(chain) as i64)
}

fn completion_countdown_parts(delegation: &Delegation, now: DateTime) -> Option<Vec<GemDurationPart>> {
    remaining_parts(delegation.base.completion_date?, now)
}

fn remaining_parts(date: DateTime, now: DateTime) -> Option<Vec<GemDurationPart>> {
    let remaining = (date - now).as_secs();
    (remaining > 0).then(|| countdown_parts(remaining as i64))
}

fn min_stake_amount(chain: Chain) -> BigInt {
    chain.stake_config().map(|config| BigInt::from(config.min_stake_amount)).unwrap_or_default()
}

fn can_change_amount_on_unstake(chain: Chain) -> bool {
    chain.stake_config().is_some_and(|config| config.change_amount_on_unstake)
}

pub fn uses_freeze(chain: Chain) -> bool {
    chain.stake_config().is_some_and(|config| config.uses_freeze)
}

pub fn uses_whole_amounts(chain: Chain) -> bool {
    chain.stake_config().is_some_and(|config| config.uses_whole_amounts)
}

fn resource_options(chain: Chain) -> Vec<Resource> {
    match uses_freeze(chain) {
        true => vec![Resource::Bandwidth, Resource::Energy],
        false => Vec::new(),
    }
}

fn default_resource(chain: Chain) -> Resource {
    resource_options(chain).first().copied().unwrap_or(Resource::Bandwidth)
}

fn stake_actions(wallet_type: WalletType, chain: Chain, validators: &[DelegationValidator], balance: &GemAssetBalance, delegations: &[Delegation], unavailable_topic: Option<&GemInfoTopic>, now: DateTime) -> Vec<GemStakeActionItem> {
    let Some(config) = chain.stake_config().filter(|_| wallet_type != WalletType::View) else {
        return vec![];
    };
    let uses_freeze = config.uses_freeze;
    let requires_frozen_balance = requires_frozen_balance(chain, &(&balance.frozen + &balance.locked));
    let resource = default_resource(chain);
    let destination = |action| match action {
        GemStakeActionKind::Stake => recommended_validator(chain, validators.to_vec()).map(|validator| GemStakeDestination::Amount {
            input: GemStakeAmountInput::Stake { validator },
        }),
        GemStakeActionKind::Freeze => Some(GemStakeDestination::Amount {
            input: GemStakeAmountInput::Freeze { resource },
        }),
        GemStakeActionKind::Unfreeze => Some(GemStakeDestination::Amount {
            input: GemStakeAmountInput::Unfreeze { resource },
        }),
        GemStakeActionKind::ClaimRewards => claim_destination(chain, &balance.rewards, delegations.to_vec()),
    };
    let item = |kind: GemStakeActionKind, value: Option<GemFormattedNumber>, requires_frozen_balance: bool| GemStakeActionItem {
        kind,
        row: GemListRow::Action {
            title: action_title(kind),
            value,
            info: requires_frozen_balance.then_some(GemInfoTopic::StakeFrozenRequired),
        },
        action: match requires_frozen_balance {
            true => GemStakeAction::FrozenBalanceInfo,
            false => destination(kind).map_or(GemStakeAction::Disabled, |destination| stake_action(kind, balance, destination, unavailable_topic, now)),
        },
    };
    let rewards = &balance.rewards;
    [
        Some(item(GemStakeActionKind::Stake, None, requires_frozen_balance)),
        uses_freeze.then(|| item(GemStakeActionKind::Freeze, None, false)),
        uses_freeze.then(|| item(GemStakeActionKind::Unfreeze, None, false)),
        can_claim_stake_rewards(chain, rewards).then(|| item(GemStakeActionKind::ClaimRewards, Some(rewards_amount(chain, rewards)), false)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn stake_action(kind: GemStakeActionKind, balance: &GemAssetBalance, destination: GemStakeDestination, unavailable_topic: Option<&GemInfoTopic>, now: DateTime) -> GemStakeAction {
    if kind == GemStakeActionKind::ClaimRewards
        && let Some(remaining) = rewards_remaining(balance, now)
    {
        return GemStakeAction::Info {
            topic: GemInfoTopic::RewardsLockup { chain: balance.asset_id.chain, remaining },
        };
    }
    match (&destination, unavailable_topic) {
        (GemStakeDestination::Amount { input }, Some(topic)) if requires_staking_feature(input) => GemStakeAction::Info { topic: topic.clone() },
        (GemStakeDestination::Amount { .. } | GemStakeDestination::Confirm { .. }, _) => GemStakeAction::Open { destination },
    }
}

fn rewards_remaining(balance: &GemAssetBalance, now: DateTime) -> Option<Vec<GemDurationPart>> {
    remaining_parts(balance.metadata.as_ref()?.rewards_available_at?, now)
}

fn action_title(action: GemStakeActionKind) -> GemListRowTitle {
    match action {
        GemStakeActionKind::Stake => GemListRowTitle::Stake,
        GemStakeActionKind::Freeze => GemListRowTitle::Freeze,
        GemStakeActionKind::Unfreeze => GemListRowTitle::Unfreeze,
        GemStakeActionKind::ClaimRewards => GemListRowTitle::ClaimRewards,
    }
}

fn rewards_amount(chain: Chain, rewards: &BigUint) -> GemFormattedNumber {
    let asset = Asset::from_chain(chain);
    GemFormattedNumber::amount(BigNumberFormatter::f64_value(rewards, asset.decimals), Some(asset.symbol), ValueStyle::Auto)
}

fn claim_destination(chain: Chain, rewards: &BigUint, delegations: Vec<Delegation>) -> Option<GemStakeDestination> {
    let confirm = |validators, value| GemStakeDestination::Confirm {
        transfer: transfer_rules::stake_transfer_data(Asset::from_chain(chain), StakeType::Rewards(validators), value, false),
    };
    let with_rewards: Vec<Delegation> = delegations.into_iter().filter(|delegation| delegation.base.rewards > BigUint::ZERO).collect();
    match (chain.stake_config()?.rewards_claim?, with_rewards.as_slice()) {
        (RewardsClaim::Account, _) => Some(confirm(vec![], BigInt::from(rewards.clone()))),
        (RewardsClaim::AllValidators | RewardsClaim::Validator, []) => None,
        (RewardsClaim::Validator, [first, _, ..]) => Some(GemStakeDestination::Amount {
            input: GemStakeAmountInput::Rewards {
                validator: first.validator.clone(),
                delegations: with_rewards.clone(),
            },
        }),
        (RewardsClaim::AllValidators, _) | (RewardsClaim::Validator, [_]) => Some(confirm(
            with_rewards.iter().map(|delegation| delegation.validator.clone()).collect(),
            BigInt::from(with_rewards.iter().map(|delegation| delegation.base.rewards.clone()).sum::<BigUint>()),
        )),
    }
}

impl GemAssetBalance {
    pub fn detail_rows(&self, chain: Chain, is_stake_enabled: bool) -> Vec<GemBalanceRow> {
        let positive = |value: &GemBigUint| (*value > GemBigUint::ZERO).then(|| value.clone());
        let rows: Vec<GemBalanceRow> = [
            self.shows_stake_balance(chain, is_stake_enabled).then(|| GemBalanceRow::Staked { value: self.staked_value(chain) }),
            positive(&self.earn).filter(|_| EARN_OFFERED).map(|value| GemBalanceRow::Earn { value }),
            positive(&self.pending_unconfirmed).map(|value| GemBalanceRow::PendingUnconfirmed { value }),
            positive(&self.reserved).map(|value| GemBalanceRow::Reserved {
                value,
                url: account_activation_fee_url(chain),
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        let held_beyond_available = [&self.frozen, &self.locked, &self.pending, &self.pending_unconfirmed, &self.staked, &self.rewards, &self.reserved, &self.earn]
            .into_iter()
            .any(|value| *value > GemBigUint::ZERO);
        if held_beyond_available {
            std::iter::once(GemBalanceRow::Available { value: self.available.clone() }).chain(rows).collect()
        } else {
            rows
        }
    }
}

impl GemAssetBalance {
    pub fn staked_value(&self, chain: Chain) -> GemBigUint {
        let principal = if uses_freeze(chain) { &self.frozen + &self.locked } else { self.staked.clone() };
        principal + &self.pending + &self.rewards
    }

    fn shows_stake_balance(&self, chain: Chain, is_stake_enabled: bool) -> bool {
        chain.is_stake_supported() && (is_stake_enabled || self.staked_value(chain) > GemBigUint::ZERO)
    }
}

pub fn earn_view(input: GemEarnInput) -> GemEarnView {
    let GemEarnInput {
        wallet_type,
        asset,
        providers,
        delegations,
        asset_apr,
        price,
        currency,
        state,
    } = input;
    let providers = selectable_validators(providers);
    let deposit_provider = (wallet_type != WalletType::View).then(|| providers.first().cloned()).flatten();
    let positions: Vec<GemStakeDelegationItem> = sorted_delegations(positions(delegations))
        .into_iter()
        .map(|delegation| GemStakeDelegationItem {
            id: delegation.base.id(),
            row: delegation_list_row(&delegation, &asset, price, currency.clone()),
            destination: delegation_destination(wallet_type, asset.clone(), delegation.clone()),
            delegation,
        })
        .collect();
    GemEarnView {
        asset: crate::services::assets::rules::asset_text(&asset),
        rate_row: earn_rate_row(&state, &providers, asset_apr),
        sections: [deposit_provider.is_some().then_some(GemEarnSection::Manage), (!positions.is_empty()).then_some(GemEarnSection::Positions)]
            .into_iter()
            .flatten()
            .collect(),
        deposit_row: GemListRow::Action {
            title: GemListRowTitle::Deposit,
            value: None,
            info: None,
        },
        deposit_provider,
        positions_phase: GemListPhase::once_loaded(state, !positions.is_empty(), empty_state(GemEmptyStateKind::Earn)),
        positions,
    }
}

fn earn_rate_row(state: &GemLoadState, providers: &[DelegationValidator], asset_apr: Option<f64>) -> GemListRow {
    match (state, providers.is_empty()) {
        (GemLoadState::Error { error }, true) => GemListRow::Error { error: error.clone() },
        (GemLoadState::Loading, true) => GemListRow::Loading,
        (GemLoadState::NoData, _) | (GemLoadState::Data, true) => GemListRow::Text {
            title: GemListRowTitle::NoData,
            value: String::new(),
        },
        (GemLoadState::Loading | GemLoadState::Data | GemLoadState::Error { .. }, false) => earn_apr_row(providers, asset_apr),
    }
}

fn selectable_validators(validators: Vec<DelegationValidator>) -> Vec<DelegationValidator> {
    let mut selectable: Vec<DelegationValidator> = validators
        .into_iter()
        .filter(|validator| validator.is_active && !validator.name.trim().is_empty() && !DelegationValidator::is_system_id(&validator.id))
        .collect();
    selectable.sort_by(|left, right| right.apr.total_cmp(&left.apr));
    selectable
}

fn recommended_validator_ids(chain: Chain) -> Vec<String> {
    get_validators().remove(chain.as_ref()).unwrap_or_default()
}

fn recommended_validators(chain: Chain, validators: &[DelegationValidator]) -> Vec<DelegationValidator> {
    let recommended = recommended_validator_ids(chain);
    validators.iter().filter(|validator| recommended.contains(&validator.id)).cloned().collect()
}

fn recommended_validator(chain: Chain, validators: Vec<DelegationValidator>) -> Option<DelegationValidator> {
    let recommended = recommended_validators(chain, &validators);
    if recommended.is_empty() {
        return validators.into_iter().next();
    }
    let index = random::index(recommended.len()).unwrap_or_default();
    recommended.into_iter().nth(index)
}

fn redelegate_validators(validators: &[DelegationValidator], delegation: &Delegation) -> Vec<DelegationValidator> {
    selectable_validators(validators.to_vec()).into_iter().filter(|validator| validator.id != delegation.validator.id).collect()
}

pub fn amount_selection(chain: Chain, input: &GemStakeAmountInput) -> GemStakeAmountSelection {
    let validator = |validator: &DelegationValidator, can_select: bool| GemStakeAmountSelection::Validator {
        validator: validator_row(validator),
        can_select,
    };
    match input {
        GemStakeAmountInput::Stake { validator: selected } | GemStakeAmountInput::Redelegate { validator: selected, .. } => validator(selected, true),
        GemStakeAmountInput::Unstake { delegation } | GemStakeAmountInput::Withdraw { delegation } => validator(&delegation.validator, false),
        GemStakeAmountInput::Rewards { delegations, validator: selected } => validator(selected, delegations.len() > 1),
        GemStakeAmountInput::Freeze { resource } | GemStakeAmountInput::Unfreeze { resource } => GemStakeAmountSelection::Resource {
            options: resource_options(chain),
            selected: *resource,
        },
    }
}

pub fn validator_options(chain: Chain, input: &GemStakeAmountInput, validators: Vec<DelegationValidator>) -> GemGroupList {
    let selected_validator_id = match amount_selection(chain, input) {
        GemStakeAmountSelection::Validator { validator, .. } => Some(validator.validator.id),
        GemStakeAmountSelection::Resource { .. } => None,
    };
    let (options, recommended) = match input {
        GemStakeAmountInput::Stake { .. } => {
            let options = selectable_validators(validators);
            let recommended = recommended_validators(chain, &options);
            (options, recommended)
        }
        GemStakeAmountInput::Redelegate { delegation, .. } => {
            let options = redelegate_validators(&validators, delegation);
            let recommended = recommended_validators(chain, &options);
            (options, recommended)
        }
        GemStakeAmountInput::Rewards { delegations, .. } => (delegations.iter().map(|delegation| delegation.validator.clone()).collect(), vec![]),
        GemStakeAmountInput::Unstake { delegation } | GemStakeAmountInput::Withdraw { delegation } => (vec![delegation.validator.clone()], vec![]),
        GemStakeAmountInput::Freeze { .. } | GemStakeAmountInput::Unfreeze { .. } => (vec![], vec![]),
    };
    let group = |title, validators: Vec<DelegationValidator>| {
        (!validators.is_empty()).then(|| {
            let items = validators
                .iter()
                .map(|validator| GemListItem::Validator {
                    row: validator_row(validator),
                    is_selected: selected_validator_id.as_ref() == Some(&validator.id),
                })
                .collect();
            GemGroup::new(title, items)
        })
    };
    let groups: Vec<GemGroup> = [group(GemListSectionTitle::Recommended, recommended), group(GemListSectionTitle::Active, options)].into_iter().flatten().collect();
    GemGroupList {
        phase: GemListPhase::local(!groups.is_empty(), empty_state(GemEmptyStateKind::Validators)),
        groups,
    }
}

pub fn stake_type(input: &GemStakeAmountInput) -> StakeType {
    match input {
        GemStakeAmountInput::Stake { validator } => StakeType::Stake(validator.clone()),
        GemStakeAmountInput::Redelegate { delegation, validator } => StakeType::Redelegate(RedelegateData {
            delegation: delegation.clone(),
            to_validator: validator.clone(),
        }),
        GemStakeAmountInput::Unstake { delegation } => StakeType::Unstake(delegation.clone()),
        GemStakeAmountInput::Withdraw { delegation } => StakeType::Withdraw(delegation.clone()),
        GemStakeAmountInput::Rewards { validator, .. } => StakeType::Rewards(vec![validator.clone()]),
        GemStakeAmountInput::Freeze { resource } => StakeType::Freeze(*resource),
        GemStakeAmountInput::Unfreeze { resource } => StakeType::Unfreeze(*resource),
    }
}

pub fn with_validator(input: &GemStakeAmountInput, validator: DelegationValidator) -> GemStakeAmountInput {
    match input {
        GemStakeAmountInput::Stake { .. } => GemStakeAmountInput::Stake { validator },
        GemStakeAmountInput::Redelegate { delegation, .. } => GemStakeAmountInput::Redelegate { delegation: delegation.clone(), validator },
        GemStakeAmountInput::Rewards { delegations, .. } => GemStakeAmountInput::Rewards { delegations: delegations.clone(), validator },
        GemStakeAmountInput::Unstake { .. } | GemStakeAmountInput::Withdraw { .. } | GemStakeAmountInput::Freeze { .. } | GemStakeAmountInput::Unfreeze { .. } => input.clone(),
    }
}

pub fn with_resource(input: &GemStakeAmountInput, resource: Resource) -> GemStakeAmountInput {
    match input {
        GemStakeAmountInput::Freeze { .. } => GemStakeAmountInput::Freeze { resource },
        GemStakeAmountInput::Unfreeze { .. } => GemStakeAmountInput::Unfreeze { resource },
        GemStakeAmountInput::Stake { .. } | GemStakeAmountInput::Redelegate { .. } | GemStakeAmountInput::Unstake { .. } | GemStakeAmountInput::Withdraw { .. } | GemStakeAmountInput::Rewards { .. } => input.clone(),
    }
}

pub fn changed_validators(validators: Vec<DelegationValidator>, stored: &[DelegationValidator]) -> Vec<DelegationValidator> {
    validators.into_iter().filter(|validator| !stored.contains(validator)).collect()
}

pub fn validator_names(validators: Vec<DelegationValidator>) -> HashMap<String, String> {
    validators.into_iter().filter(|validator| !validator.name.is_empty()).map(|validator| (validator.id, validator.name)).collect()
}

pub fn merge_validators(validators: Vec<DelegationValidator>, delegation_validators: Vec<DelegationValidator>, names: &HashMap<String, String>) -> Vec<DelegationValidator> {
    let active_ids: HashSet<String> = validators.iter().map(|validator| validator.id.clone()).collect();
    validators
        .into_iter()
        .chain(delegation_validators.into_iter().filter(|validator| !active_ids.contains(&validator.id)))
        .map(|mut validator| {
            if validator.name.is_empty() {
                validator.name = names.get(&validator.id).cloned().unwrap_or_default();
            }
            validator
        })
        .collect()
}

fn inactive_validator(chain: Chain, id: String, name: String) -> DelegationValidator {
    DelegationValidator {
        chain,
        id,
        name,
        is_active: false,
        commission: 0.0,
        apr: 0.0,
        provider_type: StakeProviderType::Stake,
    }
}

pub fn missing_validators(chain: Chain, delegations: &[DelegationBase], existing: &HashMap<String, DelegationValidator>, names: &HashMap<String, String>) -> Vec<DelegationValidator> {
    unique(delegations.iter().map(|delegation| delegation.validator_id.clone()).filter(|id| !existing.contains_key(id)))
        .into_iter()
        .map(|id| {
            let name = names.get(&id).non_empty().cloned().unwrap_or_else(|| id.clone());
            inactive_validator(chain, id, name)
        })
        .collect()
}

pub fn delegations_with_state(delegations: Vec<DelegationBase>, validators: &HashMap<String, DelegationValidator>) -> Vec<DelegationBase> {
    delegations
        .into_iter()
        .map(|mut delegation| {
            if let Some(validator) = validators.get(&delegation.validator_id)
                && delegation.state == DelegationState::Active
                && !validator.is_active
            {
                delegation.state = DelegationState::Inactive;
            }
            delegation
        })
        .collect()
}

pub fn stale_delegation_ids(existing_ids: Vec<String>, incoming: &[DelegationBase]) -> Vec<String> {
    stale(existing_ids, incoming.iter().map(DelegationBase::id))
}

pub fn stale_validator_ids(existing: Vec<DelegationValidator>, incoming: &[DelegationValidator]) -> Vec<String> {
    stale(
        existing.into_iter().filter(|validator| validator.is_active).map(|validator| validator.id),
        incoming.iter().map(|validator| validator.id.clone()),
    )
}

pub fn validator_address_names(validators: &[DelegationValidator]) -> Vec<AddressName> {
    validators
        .iter()
        .filter(|validator| !validator.name.is_empty())
        .map(|validator| AddressName {
            chain: validator.chain,
            address: validator.id.clone(),
            name: validator.name.clone(),
            address_type: AddressType::Validator,
            status: VerificationStatus::Verified,
            image_url: None,
        })
        .collect()
}

pub fn earn_validators(providers: Vec<DelegationValidator>, apr: f64) -> Vec<DelegationValidator> {
    providers.into_iter().map(|provider| DelegationValidator { apr, ..provider }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duration_formatter::GemDurationUnit;
    use crate::services::transfer::GemTransferData;
    use primitives::{AssetData, Balance, BalanceMetadata, DurationExt, HOUR, MINUTE, Resource, TransactionInputType};
    use std::time::Duration;

    #[test]
    fn test_delegation_details_title_follows_the_provider_and_the_header_keeps_its_precision() {
        let asset = Asset::from_chain(Chain::Cosmos);
        let details = |provider, rewards: u64| {
            let mut delegation = Delegation::mock();
            delegation.validator.provider_type = provider;
            delegation.base.balance = BigUint::from(838u64);
            delegation.base.rewards = BigUint::from(rewards);
            delegation.base.state = DelegationState::Active;
            delegation.base.asset_id = asset.id.clone();
            delegation_details(WalletType::Multicoin, &delegation, &asset, Some(2.0), Currency::USD, vec![], &[], None, DateTime::now())
        };

        assert_eq!(
            details(StakeProviderType::Earn, 0).title,
            GemLocalizedText::StakeProvider { provider: StakeProviderType::Earn },
            "an earn position is not titled Stake"
        );
        assert_eq!(details(StakeProviderType::Stake, 0).title, GemLocalizedText::StakeProvider { provider: StakeProviderType::Stake });

        let earning = details(StakeProviderType::Stake, 500_000);
        let amount = |style| GemLocalizedText::Number {
            number: GemFormattedNumber::asset_amount(&BigInt::from(838u64), &asset, style),
        };
        assert_eq!(earning.value_header.title, amount(ValueStyle::Auto), "the details header keeps the auto precision, not the list row's short one");
        assert_ne!(earning.value_header.title, amount(ValueStyle::Short));
        assert!(earning.claim.is_some(), "rewards worth claiming come with the transfer that claims them");
        assert!(details(StakeProviderType::Stake, 0).claim.is_none(), "nothing to claim is no transfer");
    }

    #[test]
    fn test_a_delegation_row_greys_an_empty_stake_and_shows_rewards_only_when_there_are_some() {
        let asset = Asset::from_chain(Chain::Cosmos);
        let row = |balance: u64, rewards: u64, state| {
            let mut delegation = Delegation::mock();
            delegation.base.balance = BigUint::from(balance);
            delegation.base.rewards = BigUint::from(rewards);
            delegation.base.state = state;
            delegation_list_row(&delegation, &asset, Some(2.0), Currency::USD)
        };

        let held = row(2_000_000, 500_000, DelegationState::Active);
        assert_eq!(held.balance.tone, GemValueTone::Plain);
        assert_eq!(held.balance.value, 2.0);
        assert_eq!(held.fiat.expect("a priced stake is worth something").value, 4.0);
        assert_eq!(held.rewards.expect("active rewards are shown").value, 0.5);
        assert_eq!(held.rewards_fiat.expect("and are worth something").value, 1.0);

        let empty = row(0, 0, DelegationState::Active);
        assert_eq!(empty.balance.tone, GemValueTone::Neutral, "an empty stake greys on both apps");
        assert_eq!(empty.fiat, None, "and is worth nothing the row can name");
        assert_eq!(empty.rewards, None);

        assert_eq!(row(2_000_000, 500_000, DelegationState::Pending).rewards, None, "only an active delegation is earning");
    }

    #[test]
    fn test_validator_display_name() {
        let solana = DelegationValidator {
            chain: Chain::Solana,
            id: "8GbwASqdpw4dVcwbWUxbHXMrjyQx2aKkoBR5H1GJF8iD".to_string(),
            name: String::new(),
            ..DelegationValidator::mock()
        };
        assert_eq!(validator_display_name(&DelegationValidator::mock()), "Test Validator");
        assert_eq!(validator_display_name(&solana), "8GbwA...JF8iD");

        let earn = DelegationValidator {
            id: "yo".to_string(),
            name: String::new(),
            provider_type: StakeProviderType::Earn,
            ..DelegationValidator::mock()
        };
        assert_eq!(validator_display_name(&earn), "yo");
    }

    #[test]
    fn test_a_validator_row_names_the_validator_and_picks_its_image() {
        let row = validator_row(&DelegationValidator {
            chain: Chain::Solana,
            id: "8GbwASqdpw4dVcwbWUxbHXMrjyQx2aKkoBR5H1GJF8iD".to_string(),
            name: String::new(),
            ..DelegationValidator::mock()
        });
        assert_eq!(row.name, "8GbwA...JF8iD");
        assert_eq!(row.placeholder, "8");
        assert!(row.image_url.contains("8GbwASqdpw4dVcwbWUxbHXMrjyQx2aKkoBR5H1GJF8iD"), "a staking validator draws its own logo");
        assert_eq!(row.provider, None);

        let earn = DelegationValidator {
            id: "yo".to_string(),
            provider_type: StakeProviderType::Earn,
            ..DelegationValidator::mock()
        };
        assert_eq!(validator_row(&earn).provider, Some(YieldProvider::Yo));

        let paying = DelegationValidator { apr: 5.0, ..DelegationValidator::mock() };
        assert_eq!(
            validator_row(&paying).apr,
            GemLocalizedText::Apr {
                value: Some(GemFormattedNumber::percentage(5.0, GemPercentageStyle::Unsigned))
            },
            "the row says APR once, not a bare percent each app labels itself"
        );
        let idle = DelegationValidator { apr: 0.0, ..DelegationValidator::mock() };
        assert_eq!(validator_row(&idle).apr, GemLocalizedText::Apr { value: None }, "a validator paying nothing shows no rate");

        let unknown = DelegationValidator {
            id: "not-a-provider".to_string(),
            provider_type: StakeProviderType::Earn,
            ..DelegationValidator::mock()
        };
        assert_eq!(validator_row(&unknown).provider, None, "an unknown yield provider falls back to the logo");
    }

    #[test]
    fn test_validator_address_names() {
        let named = DelegationValidator {
            chain: Chain::Solana,
            id: "8GbwASqdpw4dVcwbWUxbHXMrjyQx2aKkoBR5H1GJF8iD".to_string(),
            name: "Everstake".to_string(),
            ..DelegationValidator::mock()
        };

        let names = validator_address_names(&[named.clone(), DelegationValidator { name: String::new(), ..named.clone() }]);

        assert_eq!(names.len(), 1);
        assert_eq!(names[0].name, "Everstake");
        assert_eq!(names[0].address, named.id);
    }

    #[test]
    fn test_a_chain_without_staking_answers_instead_of_failing() {
        assert_eq!(lock_time_seconds(Chain::Bitcoin), 0);
        assert_eq!(min_stake_amount(Chain::Bitcoin), BigInt::ZERO);
        assert!(!can_change_amount_on_unstake(Chain::Bitcoin));
        assert!(!uses_freeze(Chain::Bitcoin));
        assert!(!uses_whole_amounts(Chain::Bitcoin));

        assert!(uses_freeze(Chain::Tron));
        assert!(uses_whole_amounts(Chain::Tron));
        assert!(lock_time_seconds(Chain::Sui) > 0);
        assert!(min_stake_amount(Chain::Sui) > BigInt::ZERO);
    }

    #[test]
    fn test_only_tron_stakes_by_freezing_in_whole_amounts() {
        assert!(uses_whole_amounts(Chain::Tron));
        assert!(!uses_whole_amounts(Chain::Solana));
        assert!(uses_freeze(Chain::Tron));
        assert!(!uses_freeze(Chain::Cosmos));
        assert!(!uses_freeze(Chain::Solana));
    }

    #[test]
    fn test_validator_explorer_address_skips_system_and_earn_validators() {
        assert_eq!(validator_explorer_address(&DelegationValidator::mock_cosmos("cosmosvaloper1")), Some("cosmosvaloper1".to_string()));
        assert_eq!(validator_explorer_address(&DelegationValidator::mock_cosmos(DelegationValidator::SYSTEM_ID)), None);
        assert_eq!(validator_explorer_address(&DelegationValidator::mock_cosmos("unstaking")), None);
        assert_eq!(
            validator_explorer_address(&DelegationValidator {
                provider_type: StakeProviderType::Earn,
                ..DelegationValidator::mock_cosmos("cosmosvaloper1")
            }),
            None
        );
    }

    #[test]
    fn test_validator_menu_copies_the_validator_and_views_it_on_the_explorer() {
        let validator = DelegationValidator::mock_cosmos("cosmosvaloper1");
        let explorer = BlockExplorerLink {
            name: "Mintscan".to_string(),
            link: "https://www.mintscan.io/cosmos/validators/cosmosvaloper1".to_string(),
        };

        match validator_menu(&validator, Some(explorer)).as_slice() {
            [GemRowMenuItem::Copy { copy }, GemRowMenuItem::Open { title, url }] => {
                assert_eq!(copy.value, "cosmosvaloper1");
                assert_eq!(*title, GemLocalizedText::ViewOn { name: "Mintscan".to_string() });
                assert_eq!(url, "https://www.mintscan.io/cosmos/validators/cosmosvaloper1");
            }
            menu => panic!("unexpected menu {menu:?}"),
        }
        assert!(validator_menu(&validator, None).is_empty());
    }

    #[test]
    fn test_the_stake_screen_shows_only_the_info_rows_its_chain_has() {
        let titles = |asset: &Asset, apr: Option<f64>| {
            stake_info_rows(asset, apr)
                .into_iter()
                .map(|row| match row {
                    GemListRow::Amount { title, .. } | GemListRow::Duration { title, .. } => title,
                    other => panic!("unexpected row {other:?}"),
                })
                .collect::<Vec<_>>()
        };
        let cosmos = Asset::from_chain(Chain::Cosmos);
        let ethereum = Asset::from_chain(Chain::Ethereum);

        assert_eq!(titles(&cosmos, Some(0.0)), vec![GemListRowTitle::LockTime], "an apr of zero is not an apr row");
        assert_eq!(titles(&cosmos, None), vec![GemListRowTitle::LockTime]);
        assert_eq!(titles(&cosmos, Some(12.5)), vec![GemListRowTitle::StakeApr, GemListRowTitle::LockTime]);
        assert_eq!(
            titles(&ethereum, Some(3.0)),
            vec![GemListRowTitle::StakeApr, GemListRowTitle::LockTime, GemListRowTitle::MinimumAmount],
            "a chain with a minimum states it"
        );
    }

    #[test]
    fn test_the_stake_info_rows_carry_finished_values_and_their_explanations() {
        let tron = Asset::from_chain(Chain::Tron);

        let rows = stake_info_rows(&tron, Some(12.5));

        assert_eq!(
            rows[0],
            GemListRow::Amount {
                title: GemListRowTitle::StakeApr,
                amount: GemFormattedNumber::percentage(12.5, GemPercentageStyle::Unsigned).toned(),
                info: Some(GemInfoTopic::StakeApr { chain: Chain::Tron }),
            }
        );
        assert_eq!(
            rows[1],
            GemListRow::Duration {
                title: GemListRowTitle::LockTime,
                parts: lock_time_parts(Chain::Tron).unwrap(),
                info: Some(GemInfoTopic::StakeLockTime { chain: Chain::Tron }),
                estimate: false,
            }
        );
        assert_eq!(
            rows[2],
            GemListRow::Amount {
                title: GemListRowTitle::MinimumAmount,
                amount: GemFormattedNumber::amount(1.0, Some("TRX".to_string()), ValueStyle::Auto),
                info: None,
            }
        );
    }

    #[test]
    fn test_the_stake_sections_follow_what_the_chain_and_wallet_offer() {
        assert_eq!(stake_sections(true, true, true), vec![GemStakeSection::Manage, GemStakeSection::Resources, GemStakeSection::Delegations]);
        assert_eq!(
            stake_sections(false, false, true),
            vec![GemStakeSection::Delegations],
            "a chain without freezing and a wallet with no actions keeps only its delegations"
        );
        assert!(stake_sections(false, false, false).is_empty(), "an empty wallet has no delegations section to title");
    }

    #[test]
    fn test_a_delegation_shows_its_finished_rows() {
        let now = DateTime::now();
        let active = Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 100);
        assert_eq!(
            delegation_rows(&active, now),
            vec![
                GemListRow::Provider {
                    title: GemListRowTitle::Validator,
                    name: "Test Validator".to_string(),
                    contract: Some(active.validator.id.clone()),
                },
                GemListRow::Amount {
                    title: GemListRowTitle::StakeApr,
                    amount: GemFormattedNumber::percentage(0.08, GemPercentageStyle::Unsigned).toned(),
                    info: None,
                },
                GemListRow::Label {
                    title: GemListRowTitle::Status,
                    text: GemLocalizedText::DelegationState { state: DelegationState::Active },
                    tone: GemValueTone::Positive,
                    info: None,
                    progress: false,
                },
            ]
        );

        let mut pending = Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Deactivating, 0);
        pending.base.completion_date = Some(now + Duration::days(2));
        let rows = delegation_rows(&pending, now);
        assert_eq!(
            rows.first(),
            Some(&GemListRow::Provider {
                title: GemListRowTitle::Validator,
                name: "Test Validator".to_string(),
                contract: Some(pending.validator.id),
            }),
            "a validator opens its address details"
        );
        assert!(matches!(
            rows.last(),
            Some(GemListRow::Duration { title: GemListRowTitle::AvailableIn, parts, .. }) if parts.first().map(|part| (part.value, part.unit)) == Some((2, GemDurationUnit::Day))
        ));

        let mut inactive_validator = active.clone();
        inactive_validator.validator.is_active = false;
        assert!(
            delegation_rows(&inactive_validator, now).contains(&GemListRow::Amount {
                title: GemListRowTitle::StakeApr,
                amount: GemFormattedNumber::percentage(0.08, GemPercentageStyle::Unsigned),
                info: None,
            }),
            "an inactive validator's APR is not shown as earning"
        );

        let no_apr = Delegation {
            validator: DelegationValidator { apr: 0.0, ..active.validator.clone() },
            ..active
        };
        assert!(!delegation_rows(&no_apr, now).iter().any(|row| matches!(row, GemListRow::Amount { .. })));

        let earn = Delegation::mock_with(Chain::Ethereum, StakeProviderType::Earn, DelegationState::Pending, 0);
        let rows = delegation_rows(&earn, now);
        assert!(matches!(
            rows.first(),
            Some(GemListRow::Provider {
                title: GemListRowTitle::Provider,
                contract: Some(_),
                ..
            })
        ));
        assert!(!rows.iter().any(|row| matches!(row, GemListRow::Duration { .. })), "earn positions have no completion countdown");
    }

    #[test]
    fn test_the_system_unstaking_validator_opens_nothing() {
        let mut delegation = Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 100);
        delegation.validator = DelegationValidator::mock_cosmos(DelegationValidator::SYSTEM_ID);

        assert!(matches!(delegation_rows(&delegation, DateTime::now()).first(), Some(GemListRow::Provider { contract: None, .. })));
    }

    #[test]
    fn test_solana_lock_time_is_one_epoch() {
        assert_eq!(lock_time_parts(Chain::Solana), Some(vec![GemDurationPart { value: 1, unit: GemDurationUnit::Day }]));
    }

    #[test]
    fn test_the_lock_time_reads_as_whole_days() {
        assert_eq!(
            lock_time_parts(Chain::Cosmos),
            Some(vec![GemDurationPart {
                value: (lock_time_seconds(Chain::Cosmos) / 86_400) as i64,
                unit: GemDurationUnit::Day
            }])
        );
        assert_eq!(lock_time_parts(Chain::Bitcoin), None);
    }

    #[test]
    fn test_an_activating_delegation_explains_its_status() {
        let now = DateTime::now();
        let status_info = |delegation: &Delegation| {
            delegation_rows(delegation, now).into_iter().find_map(|row| match row {
                GemListRow::Label { title: GemListRowTitle::Status, info, .. } => Some(info),
                _ => None,
            })
        };

        let activating = Delegation::mock_with(Chain::Ethereum, StakeProviderType::Stake, DelegationState::Activating, 0);
        assert_eq!(status_info(&activating), Some(Some(GemInfoTopic::StakeActivating { chain: Chain::Ethereum })));
        let active = Delegation::mock_with(Chain::Ethereum, StakeProviderType::Stake, DelegationState::Active, 0);
        assert_eq!(status_info(&active), Some(None), "only an activating stake needs the explanation");
    }

    #[test]
    fn test_a_delegation_counts_down_to_its_completion_until_it_passes() {
        let now = DateTime::now();
        let mut pending = Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Deactivating, 0);
        pending.base.completion_date = Some(now + Duration::days(2));

        assert_eq!(completion_countdown_parts(&pending, now).and_then(|parts| parts.first().map(|part| (part.value, part.unit))), Some((2, GemDurationUnit::Day)));
        pending.base.completion_date = Some(now - HOUR);
        assert_eq!(completion_countdown_parts(&pending, now), None);
        assert!(
            !delegation_rows(&pending, now).iter().any(|row| matches!(row, GemListRow::Duration { .. })),
            "a passed completion date leaves no empty countdown row"
        );
    }

    #[test]
    fn test_delegation_status_presents_the_state_and_its_tone() {
        let status = |state, provider_type| delegation_status(&Delegation::mock_with(Chain::Cosmos, provider_type, state, 100));
        let completion = |state, provider_type| completion_title(&Delegation::mock_with(Chain::Cosmos, provider_type, state, 100));

        let active = status(DelegationState::Active, StakeProviderType::Stake);
        assert_eq!((active.state, active.tone), (DelegationState::Active, GemValueTone::Positive));
        assert_eq!(completion(DelegationState::Active, StakeProviderType::Stake), None);
        let inactive = status(DelegationState::Inactive, StakeProviderType::Stake);
        assert_eq!((inactive.state, inactive.tone), (DelegationState::Inactive, GemValueTone::Negative));
        assert_eq!(completion(DelegationState::Inactive, StakeProviderType::Stake), None);
        assert_eq!(status(DelegationState::Activating, StakeProviderType::Stake).tone, GemValueTone::Warning);
        assert_eq!(completion(DelegationState::Activating, StakeProviderType::Stake), Some(GemListRowTitle::ActiveIn));
        for state in [DelegationState::Pending, DelegationState::Deactivating] {
            let pending = status(state, StakeProviderType::Stake);
            assert_eq!((pending.state, pending.tone), (state, GemValueTone::Warning));
            assert_eq!(completion(state, StakeProviderType::Stake), Some(GemListRowTitle::AvailableIn));
        }
        assert_eq!(status(DelegationState::AwaitingWithdrawal, StakeProviderType::Stake).tone, GemValueTone::Negative);
        assert_eq!(completion(DelegationState::AwaitingWithdrawal, StakeProviderType::Stake), Some(GemListRowTitle::AvailableIn));
        assert_eq!(completion(DelegationState::Pending, StakeProviderType::Earn), None);

        let mut on_inactive_validator = Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 100);
        on_inactive_validator.validator.is_active = false;
        let shown = delegation_status(&on_inactive_validator);
        assert_eq!((shown.state, shown.tone), (DelegationState::Inactive, GemValueTone::Negative));
    }

    #[test]
    fn test_delegation_rows_follow_state() {
        for state in [DelegationState::Pending, DelegationState::Activating, DelegationState::Deactivating, DelegationState::AwaitingWithdrawal] {
            let base = Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, state, 100).base;
            assert!(!shows_rewards(&base));
        }
        assert!(shows_rewards(&Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 100).base));
        assert!(!shows_rewards(&Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 0).base));
        assert!(shows_rewards(&Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Inactive, 100).base));
    }

    fn destination_kind(destination: &GemDelegationDestination) -> &'static str {
        match destination {
            GemDelegationDestination::Details => "details",
            GemDelegationDestination::Confirm { .. } => "confirm",
            GemDelegationDestination::Amount {
                request: GemAmountRequest::Stake { input }, ..
            } => match input {
                GemStakeAmountInput::Stake { .. } => "stake amount",
                GemStakeAmountInput::Redelegate { .. } => "redelegate amount",
                GemStakeAmountInput::Unstake { .. } => "unstake amount",
                GemStakeAmountInput::Withdraw { .. } | GemStakeAmountInput::Rewards { .. } | GemStakeAmountInput::Freeze { .. } | GemStakeAmountInput::Unfreeze { .. } => "other stake amount",
            },
            GemDelegationDestination::Amount {
                request: GemAmountRequest::Earn { earn_type },
                ..
            } => match earn_type {
                EarnType::Deposit(_) => "earn deposit amount",
                EarnType::Withdraw(_) => "earn withdraw amount",
            },
            GemDelegationDestination::Amount {
                request: GemAmountRequest::Transfer { .. } | GemAmountRequest::Perpetual { .. },
                ..
            } => "other amount",
        }
    }

    fn confirm_transfer(destination: GemDelegationDestination) -> GemTransferData {
        match destination {
            GemDelegationDestination::Confirm { transfer } => transfer,
            GemDelegationDestination::Details | GemDelegationDestination::Amount { .. } => panic!("expected a confirm transfer"),
        }
    }

    fn stake_confirm_transfer(destination: Option<GemStakeDestination>) -> GemTransferData {
        match destination {
            Some(GemStakeDestination::Confirm { transfer }) => transfer,
            Some(GemStakeDestination::Amount { .. }) | None => panic!("expected a confirm transfer"),
        }
    }

    #[test]
    fn test_a_delegation_action_withdraws_only_an_awaiting_withdrawal_on_a_signing_wallet() {
        let asset = Asset::from_chain(Chain::Solana);
        let awaiting = Delegation::mock_with(Chain::Solana, StakeProviderType::Stake, DelegationState::AwaitingWithdrawal, 0);
        let active = Delegation::mock_with(Chain::Solana, StakeProviderType::Stake, DelegationState::Active, 0);
        let earn_awaiting = Delegation::mock_with(Chain::Ethereum, StakeProviderType::Earn, DelegationState::AwaitingWithdrawal, 0);

        assert_eq!(destination_kind(&delegation_destination(WalletType::Multicoin, asset.clone(), active)), "details");
        assert_eq!(destination_kind(&delegation_destination(WalletType::View, asset.clone(), awaiting.clone())), "details");
        assert_eq!(
            destination_kind(&delegation_destination(WalletType::Multicoin, Asset::from_chain(Chain::Ethereum), earn_awaiting)),
            "earn withdraw amount",
            "an earn position withdraws through the amount screen"
        );
        let transfer = confirm_transfer(delegation_destination(WalletType::Multicoin, asset, awaiting.clone()));
        assert_eq!(transfer.value, BigInt::from(awaiting.base.balance.clone()));
        assert_eq!(transfer.recipient.address, awaiting.validator.id);
    }

    #[test]
    fn test_each_delegation_action_leads_to_its_screen() {
        use GemDelegationAction::*;
        let others = [DelegationValidator::mock_cosmos("other")];
        let destination = |chain, provider, action| delegation_action_destination(Asset::from_chain(chain), Delegation::mock_with(chain, provider, DelegationState::Active, 0), action, &others).unwrap();

        let GemDelegationDestination::Amount {
            asset,
            request: GemAmountRequest::Stake {
                input: GemStakeAmountInput::Stake { validator },
            },
        } = destination(Chain::Ethereum, StakeProviderType::Stake, Stake)
        else {
            panic!("stake opens the amount screen")
        };
        assert_eq!(asset, Asset::from_chain(Chain::Ethereum));
        assert_eq!(validator, Delegation::mock_with(Chain::Ethereum, StakeProviderType::Stake, DelegationState::Active, 0).validator);
        assert_eq!(destination_kind(&destination(Chain::Ethereum, StakeProviderType::Stake, Redelegate)), "redelegate amount");
        assert_eq!(
            destination_kind(&destination(Chain::Ethereum, StakeProviderType::Stake, Unstake)),
            "unstake amount",
            "a chain that unstakes a chosen amount asks for it"
        );
        assert_eq!(destination_kind(&destination(Chain::Solana, StakeProviderType::Stake, Unstake)), "confirm", "a chain that unstakes whole confirms at once");
        assert_eq!(destination_kind(&destination(Chain::Solana, StakeProviderType::Stake, Withdraw)), "confirm");
        assert_eq!(destination_kind(&destination(Chain::Ethereum, StakeProviderType::Earn, Withdraw)), "earn withdraw amount");
        assert_eq!(destination_kind(&destination(Chain::Ethereum, StakeProviderType::Earn, Deposit)), "earn deposit amount");

        let unstaked = Delegation::mock_with(Chain::Solana, StakeProviderType::Stake, DelegationState::Active, 0);
        let transfer = confirm_transfer(destination(Chain::Solana, StakeProviderType::Stake, Unstake));
        assert_eq!(transfer.value, BigInt::from(unstaked.base.balance.clone()));
        assert_eq!(transfer.recipient.address, unstaked.validator.id);
    }

    #[test]
    fn test_a_redelegate_opens_only_with_another_validator_to_move_to() {
        let delegation = Delegation::mock_with_validator(DelegationValidator::mock_cosmos("current"));
        let redelegate = |validators: &[DelegationValidator]| delegation_action_destination(Asset::from_chain(Chain::Cosmos), delegation.clone(), GemDelegationAction::Redelegate, validators);

        let Some(GemDelegationDestination::Amount {
            request: GemAmountRequest::Stake {
                input: GemStakeAmountInput::Redelegate { validator, .. },
            },
            ..
        }) = redelegate(&[DelegationValidator::mock_cosmos("current"), DelegationValidator::mock_cosmos("other")])
        else {
            panic!("a redelegate opens the amount screen")
        };
        assert_eq!(validator.id, "other");
        assert!(redelegate(&[DelegationValidator::mock_cosmos("current")]).is_none(), "the validator being left is no target");
        assert!(redelegate(&[]).is_none());
        assert!(
            redelegate(&[DelegationValidator {
                is_active: false,
                ..DelegationValidator::mock_cosmos("other")
            }])
            .is_none(),
            "an inactive validator is no target"
        );
    }

    #[test]
    fn test_the_delegation_screen_offers_only_actions_it_can_open() {
        let delegation = Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 0);
        let actions = |validators: &[DelegationValidator]| {
            delegation_details(WalletType::Multicoin, &delegation, &Asset::from_chain(Chain::Cosmos), None, Currency::USD, vec![], validators, None, DateTime::now())
                .actions
                .into_iter()
                .map(|item| item.action)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            actions(&[DelegationValidator::mock_cosmos("other")]),
            vec![GemDelegationAction::Stake, GemDelegationAction::Unstake, GemDelegationAction::Redelegate]
        );
        assert_eq!(actions(&[]), vec![GemDelegationAction::Stake, GemDelegationAction::Unstake], "no redelegate without a validator to move to");
    }

    #[test]
    fn test_unstake_in_the_lockup_explains_when_it_opens() {
        let now = DateTime::now();
        let unstake_topic = |completion_date| {
            let mut delegation = Delegation::mock_with(Chain::HyperCore, StakeProviderType::Stake, DelegationState::Active, 100);
            delegation.base.completion_date = completion_date;
            delegation_details(WalletType::Multicoin, &delegation, &Asset::from_chain(Chain::HyperCore), None, Currency::USD, vec![], &[], None, now)
                .actions
                .into_iter()
                .map(|item| match item.target {
                    GemDelegationActionTarget::Open { .. } => (item.action, None),
                    GemDelegationActionTarget::Info { topic } => (item.action, Some(topic)),
                })
                .collect::<Vec<_>>()
        };

        assert_eq!(
            unstake_topic(Some(now + Duration::from_hours(23))),
            vec![(
                GemDelegationAction::Unstake,
                Some(GemInfoTopic::StakeLockup {
                    chain: Chain::HyperCore,
                    remaining: countdown_parts(23 * 3600)
                })
            )]
        );
        assert_eq!(unstake_topic(Some(now - MINUTE)), vec![(GemDelegationAction::Unstake, None)], "the lockup is over");
        assert_eq!(unstake_topic(None), vec![(GemDelegationAction::Unstake, None)]);
    }

    #[test]
    fn test_staking_off_in_the_region_blocks_adding_to_a_delegation() {
        let region = GemInfoTopic::RegionUnavailable { country: "GB".to_string() };
        let targets_of = |delegation: Delegation, unavailable_topic: Option<&GemInfoTopic>| {
            delegation_details(
                WalletType::Multicoin,
                &delegation,
                &Asset::from_chain(delegation.base.asset_id.chain),
                None,
                Currency::USD,
                vec![],
                &[DelegationValidator::mock_cosmos("other")],
                unavailable_topic,
                DateTime::now(),
            )
            .actions
            .into_iter()
            .map(|item| match item.target {
                GemDelegationActionTarget::Open { .. } => (item.action, None),
                GemDelegationActionTarget::Info { topic } => (item.action, Some(topic)),
            })
            .collect::<Vec<_>>()
        };

        let targets = |unavailable_topic| targets_of(Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 0), unavailable_topic);

        assert_eq!(
            targets(Some(&region)),
            vec![(GemDelegationAction::Stake, Some(region.clone())), (GemDelegationAction::Unstake, None), (GemDelegationAction::Redelegate, None)],
            "adding to a stake explains the region it was turned off for"
        );
        assert_eq!(targets(None), vec![(GemDelegationAction::Stake, None), (GemDelegationAction::Unstake, None), (GemDelegationAction::Redelegate, None)]);
        assert_eq!(
            targets_of(Delegation::mock_with(Chain::Solana, StakeProviderType::Stake, DelegationState::AwaitingWithdrawal, 0), Some(&region)),
            vec![(GemDelegationAction::Withdraw, None)]
        );
        assert_eq!(
            targets_of(Delegation::mock_with(Chain::Ethereum, StakeProviderType::Earn, DelegationState::Active, 0), Some(&region)),
            vec![(GemDelegationAction::Deposit, None), (GemDelegationAction::Withdraw, None)]
        );
    }

    #[test]
    fn test_unstaked_whole_confirms_at_once() {
        let destination = |chain, provider, action| delegation_action_destination(Asset::from_chain(chain), Delegation::mock_with(chain, provider, DelegationState::Active, 0), action, &[]).unwrap();
        let unstaked = Delegation::mock_with(Chain::Solana, StakeProviderType::Stake, DelegationState::Active, 0);
        let transfer = confirm_transfer(destination(Chain::Solana, StakeProviderType::Stake, GemDelegationAction::Unstake));
        assert_eq!(transfer.value, BigInt::from(unstaked.base.balance.clone()));
        assert_eq!(transfer.recipient.address, unstaked.validator.id);
    }

    #[test]
    fn test_delegation_actions_follow_state_and_chain_config() {
        use GemDelegationAction::*;
        assert_eq!(
            delegation_actions(WalletType::Multicoin, &Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 0)),
            vec![Stake, Unstake, Redelegate]
        );
        assert_eq!(
            delegation_actions(WalletType::Multicoin, &Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Inactive, 0)),
            vec![Unstake, Redelegate]
        );
        assert_eq!(
            delegation_actions(WalletType::Multicoin, &Delegation::mock_with(Chain::Solana, StakeProviderType::Stake, DelegationState::Active, 0)),
            vec![Unstake]
        );
        assert_eq!(
            delegation_actions(WalletType::Multicoin, &Delegation::mock_with(Chain::Solana, StakeProviderType::Stake, DelegationState::AwaitingWithdrawal, 0)),
            vec![Withdraw]
        );
        assert!(delegation_actions(WalletType::Multicoin, &Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Pending, 0)).is_empty());
        assert!(delegation_actions(WalletType::View, &Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 0)).is_empty());
        assert!(delegation_actions(WalletType::Multicoin, &Delegation::mock_with(Chain::Bitcoin, StakeProviderType::Stake, DelegationState::Active, 0)).is_empty());
        assert_eq!(
            delegation_actions(WalletType::Multicoin, &Delegation::mock_with(Chain::Ethereum, StakeProviderType::Earn, DelegationState::Active, 0)),
            vec![Deposit, Withdraw]
        );
        assert_eq!(
            delegation_actions(WalletType::Multicoin, &Delegation::mock_with(Chain::Ethereum, StakeProviderType::Earn, DelegationState::Inactive, 0)),
            vec![Withdraw]
        );
    }

    #[test]
    fn test_redelegate_needs_the_minimum_where_the_chain_requires_it() {
        use GemDelegationAction::*;
        let actions = |chain: Chain, state: DelegationState, balance: u64| {
            let mut delegation = Delegation::mock_with(chain, StakeProviderType::Stake, state, 0);
            delegation.base.balance = BigUint::from(balance);
            delegation_actions(WalletType::Multicoin, &delegation)
        };
        let minimum = Chain::SmartChain.stake_config().unwrap().min_stake_amount;

        assert_eq!(actions(Chain::SmartChain, DelegationState::Active, minimum - 1), vec![Stake, Unstake]);
        assert_eq!(actions(Chain::SmartChain, DelegationState::Inactive, minimum - 1), vec![Unstake]);
        assert_eq!(actions(Chain::SmartChain, DelegationState::Active, minimum), vec![Stake, Unstake, Redelegate]);
        assert_eq!(actions(Chain::Cosmos, DelegationState::Active, 1), vec![Stake, Unstake, Redelegate]);
    }

    #[test]
    fn test_the_stake_screen_is_one_record_built_from_the_same_rules() {
        let asset = Asset::from_chain(Chain::Cosmos);
        let delegations = vec![
            Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Pending, 0),
            Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 10),
        ];
        let validators = vec![DelegationValidator::mock()];
        let state = stake_view_state(
            GemStakeInput {
                wallet_type: WalletType::Multicoin,
                asset_data: AssetData::mock(asset.clone(), Balance::coin_balance(0u32.into())),
                currency: Currency::USD,
                validators,
                delegations: delegations.clone(),
                state: GemLoadState::Loading,
            },
            Platform::IOS,
            None,
            DateTime::now(),
        );

        let sorted = sorted_delegations(delegations);
        assert_eq!(state.delegations_phase, Some(GemListPhase::Rows), "stored delegations show while the first sync runs");
        assert_eq!(state.delegations.iter().map(|item| item.delegation.clone()).collect::<Vec<_>>(), sorted);
        assert_eq!(state.sections, stake_sections(uses_freeze(Chain::Cosmos), !state.actions.is_empty(), true));
        assert_eq!(state.delegations[0].row, delegation_list_row(&sorted[0], &asset, None, Currency::USD));
        assert_eq!(
            state.delegations.iter().map(|item| item.id.clone()).collect::<Vec<_>>(),
            sorted.iter().map(|delegation| delegation.base.id()).collect::<Vec<_>>()
        );
        assert!(state.resource_rows.is_empty());
        assert_eq!(state.docs_url, Some(DocsUrl::Staking(StakeChain::Cosmos).url_for(Platform::IOS)), "the screen links its chain's staking guide");
    }

    #[test]
    fn test_no_delegations_waits_for_the_first_sync_before_saying_so() {
        let input = |state| GemStakeInput {
            wallet_type: WalletType::Multicoin,
            asset_data: AssetData::mock(Asset::from_chain(Chain::Cosmos), Balance::coin_balance(0u32.into())),
            currency: Currency::USD,
            validators: vec![DelegationValidator::mock()],
            delegations: vec![],
            state,
        };
        let error = crate::services::error::GemServiceError::Gateway { msg: "offline".to_string() };

        assert_eq!(stake_view_state(input(GemLoadState::Loading), Platform::IOS, None, DateTime::now()).delegations_phase, None);
        assert_eq!(
            stake_view_state(input(GemLoadState::Data), Platform::IOS, None, DateTime::now()).delegations_phase,
            Some(GemListPhase::Empty {
                state: empty_state(GemEmptyStateKind::Stake)
            })
        );
        assert_eq!(
            stake_view_state(input(GemLoadState::Error { error: error.clone() }), Platform::IOS, None, DateTime::now()).delegations_phase,
            Some(GemListPhase::Error { error })
        );
    }

    #[test]
    fn test_a_failed_sync_keeps_the_stored_delegations() {
        let state = stake_view_state(
            GemStakeInput {
                wallet_type: WalletType::Multicoin,
                asset_data: AssetData::mock(Asset::from_chain(Chain::Cosmos), Balance::coin_balance(0u32.into())),
                currency: Currency::USD,
                validators: vec![DelegationValidator::mock()],
                delegations: vec![Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 10)],
                state: GemLoadState::Error {
                    error: crate::services::error::GemServiceError::Offline,
                },
            },
            Platform::IOS,
            None,
            DateTime::now(),
        );

        assert_eq!(state.delegations_phase, Some(GemListPhase::Rows));
    }

    #[test]
    fn test_a_stake_action_carries_the_screen_it_opens() {
        let destination = |chain, action| {
            stake_actions(WalletType::Multicoin, chain, &[DelegationValidator::mock()], &GemAssetBalance::mock(), &[], None, DateTime::now())
                .into_iter()
                .find(|item| item.kind == action)
                .and_then(|item| match item.action {
                    GemStakeAction::Open { destination } => Some(destination),
                    GemStakeAction::FrozenBalanceInfo | GemStakeAction::Info { .. } | GemStakeAction::Disabled => None,
                })
        };

        assert!(matches!(destination(Chain::Cosmos, GemStakeActionKind::Stake), Some(GemStakeDestination::Amount { input: GemStakeAmountInput::Stake { .. } })));
        assert!(matches!(
            destination(Chain::Tron, GemStakeActionKind::Freeze),
            Some(GemStakeDestination::Amount {
                input: GemStakeAmountInput::Freeze { resource: Resource::Bandwidth }
            })
        ));
        assert_eq!(resource_options(Chain::Tron), vec![Resource::Bandwidth, Resource::Energy]);
        assert!(resource_options(Chain::Cosmos).is_empty(), "a chain that does not freeze offers no resource");
    }

    #[test]
    fn test_stake_actions_follow_the_wallet_chain_and_balance() {
        use GemStakeActionKind::*;
        let validators = |has: bool| match has {
            true => vec![DelegationValidator::mock()],
            false => Vec::new(),
        };
        let rewarded = |rewards: u64| GemAssetBalance {
            rewards: BigUint::from(rewards),
            ..GemAssetBalance::mock()
        };
        let actions = |chain, has_validators: bool, balance: GemAssetBalance, rewards: Vec<Delegation>| {
            stake_actions(WalletType::Multicoin, chain, &validators(has_validators), &balance, &rewards, None, DateTime::now())
                .into_iter()
                .map(|item| match item.action {
                    GemStakeAction::Open { .. } => (item.kind, true, false),
                    GemStakeAction::Disabled => (item.kind, false, false),
                    GemStakeAction::FrozenBalanceInfo | GemStakeAction::Info { .. } => (item.kind, true, true),
                })
                .collect::<Vec<_>>()
        };

        assert_eq!(actions(Chain::Cosmos, true, GemAssetBalance::mock(), vec![]), vec![(Stake, true, false)]);
        assert_eq!(actions(Chain::Cosmos, false, GemAssetBalance::mock(), vec![]), vec![(Stake, false, false)]);
        assert_eq!(
            actions(Chain::Cosmos, true, rewarded(5), vec![Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 5)]),
            vec![(Stake, true, false), (ClaimRewards, true, false)]
        );
        assert_eq!(
            actions(Chain::Sui, true, rewarded(5), vec![Delegation::mock_with(Chain::Sui, StakeProviderType::Stake, DelegationState::Active, 5)]),
            vec![(Stake, true, false)],
            "a chain whose rewards cannot be claimed offers no claim"
        );
        let claim = stake_actions(
            WalletType::Multicoin,
            Chain::Cosmos,
            &validators(true),
            &rewarded(1_500_000),
            &[Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 1_500_000)],
            None,
            DateTime::now(),
        )
        .into_iter()
        .find(|item| item.kind == ClaimRewards);
        assert_eq!(
            claim.map(|item| item.row),
            Some(GemListRow::Action {
                title: GemListRowTitle::ClaimRewards,
                value: Some(GemFormattedNumber::amount(1.5, Some("ATOM".to_string()), ValueStyle::Auto)),
                info: None,
            }),
            "claiming shows the rewards it would claim"
        );
        assert_eq!(
            actions(Chain::Tron, true, GemAssetBalance::mock(), vec![]),
            vec![(Stake, true, true), (Freeze, true, false), (Unfreeze, true, false)],
            "a freeze chain with nothing frozen asks for a frozen balance before staking"
        );
        assert_eq!(
            actions(Chain::Tron, true, rewarded(5), vec![]),
            vec![(Stake, true, true), (Freeze, true, false), (Unfreeze, true, false), (ClaimRewards, true, false)],
            "TRON rewards stay claimable after every vote is gone"
        );
        assert_eq!(
            actions(
                Chain::Tron,
                false,
                GemAssetBalance {
                    locked: BigUint::from(10u32),
                    ..GemAssetBalance::mock()
                },
                vec![]
            ),
            vec![(Stake, false, false), (Freeze, true, false), (Unfreeze, true, false)],
            "a locked balance counts as frozen"
        );
        assert!(
            stake_actions(
                WalletType::View,
                Chain::Cosmos,
                &validators(true),
                &GemAssetBalance::mock(),
                &[Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 5)],
                None,
                DateTime::now(),
            )
            .is_empty()
        );
        assert!(
            stake_actions(
                WalletType::Multicoin,
                Chain::Bitcoin,
                &validators(true),
                &GemAssetBalance::mock(),
                &[Delegation::mock_with(Chain::Bitcoin, StakeProviderType::Stake, DelegationState::Active, 5)],
                None,
                DateTime::now(),
            )
            .is_empty()
        );
    }

    #[test]
    fn test_claim_rewards_in_the_lockup_explains_when_it_opens() {
        let now = DateTime::now();
        let claim = |rewards_available_at| {
            let balance = GemAssetBalance {
                asset_id: Chain::Tron.as_asset_id(),
                rewards: BigUint::from(5u32),
                metadata: Some(BalanceMetadata {
                    rewards_available_at,
                    ..BalanceMetadata::default()
                }),
                ..GemAssetBalance::mock()
            };
            stake_actions(WalletType::Multicoin, Chain::Tron, &[], &balance, &[], None, now)
                .into_iter()
                .filter_map(|item| match item.action {
                    GemStakeAction::Info { topic } => Some((item.kind, item.row, Some(topic))),
                    GemStakeAction::Open { .. } => Some((item.kind, item.row, None)),
                    GemStakeAction::FrozenBalanceInfo | GemStakeAction::Disabled => None,
                })
                .find(|(kind, _, _)| *kind == GemStakeActionKind::ClaimRewards)
                .map(|(_, row, topic)| (row, topic))
                .unwrap()
        };
        let (open_row, open_topic) = claim(None);

        assert_eq!(open_topic, None);
        assert_eq!(
            claim(Some(now + HOUR * 23)),
            (
                open_row.clone(),
                Some(GemInfoTopic::RewardsLockup {
                    chain: Chain::Tron,
                    remaining: countdown_parts(23 * 3600)
                })
            ),
            "the rewards stay visible while the claim waits"
        );
        assert_eq!(claim(Some(now - MINUTE)), (open_row, None), "the wait is over");
    }

    #[test]
    fn test_staking_off_in_the_region_blocks_only_a_new_stake() {
        use GemStakeActionKind::*;
        let region = GemInfoTopic::RegionUnavailable { country: "GB".to_string() };
        let actions = |chain, validators: Vec<DelegationValidator>, balance: GemAssetBalance| {
            stake_actions(
                WalletType::Multicoin,
                chain,
                &validators,
                &balance,
                &[Delegation::mock_with(chain, StakeProviderType::Stake, DelegationState::Active, 5)],
                Some(&region),
                DateTime::now(),
            )
            .into_iter()
            .map(|item| match item.action {
                GemStakeAction::Open { .. } => (item.kind, "open"),
                GemStakeAction::FrozenBalanceInfo => (item.kind, "frozen"),
                GemStakeAction::Info { .. } => (item.kind, "region"),
                GemStakeAction::Disabled => (item.kind, "disabled"),
            })
            .collect::<Vec<_>>()
        };
        let rewarded = GemAssetBalance {
            rewards: BigUint::from(5u32),
            ..GemAssetBalance::mock()
        };
        let frozen = GemAssetBalance {
            frozen: BigUint::from(10_000_000u32),
            ..rewarded.clone()
        };

        assert_eq!(actions(Chain::Cosmos, vec![DelegationValidator::mock()], rewarded.clone()), vec![(Stake, "region"), (ClaimRewards, "open")]);
        assert_eq!(actions(Chain::Cosmos, vec![], rewarded.clone()), vec![(Stake, "disabled"), (ClaimRewards, "open")], "nothing to stake with stays disabled");
        assert_eq!(
            actions(Chain::Tron, vec![DelegationValidator::mock()], frozen),
            vec![(Stake, "region"), (Freeze, "open"), (Unfreeze, "open"), (ClaimRewards, "open")]
        );
        assert_eq!(
            actions(Chain::Tron, vec![DelegationValidator::mock()], rewarded),
            vec![(Stake, "frozen"), (Freeze, "open"), (Unfreeze, "open"), (ClaimRewards, "open")],
            "a missing frozen balance is explained first, as before"
        );
    }

    #[test]
    fn test_claim_destination() {
        let delegation = |chain, rewards| Delegation::mock_with(chain, StakeProviderType::Stake, DelegationState::Active, rewards);
        let rewards = BigUint::from(20u32);
        let claimed_validators = |transfer: &GemTransferData| {
            let TransactionInputType::Stake {
                stake_type: StakeType::Rewards(validators), ..
            } = &transfer.input_type
            else {
                panic!("expected a rewards claim");
            };
            validators.len()
        };

        let one = stake_confirm_transfer(claim_destination(Chain::Monad, &rewards, vec![delegation(Chain::Monad, 0), delegation(Chain::Monad, 7)]));
        assert_eq!((one.value.clone(), claimed_validators(&one)), (BigInt::from(7), 1), "a validator claim takes that validator's rewards");
        let several = claim_destination(Chain::Monad, &rewards, vec![delegation(Chain::Monad, 3), delegation(Chain::Monad, 4), delegation(Chain::Monad, 0)]);
        assert!(
            matches!(several, Some(GemStakeDestination::Amount { input: GemStakeAmountInput::Rewards { ref delegations, ref validator } }) if delegations.len() == 2 && *validator == delegations[0].validator),
            "claiming one of several starts from the first validator with rewards"
        );
        assert!(claim_destination(Chain::Monad, &rewards, vec![delegation(Chain::Monad, 0)]).is_none(), "nothing to claim opens nothing");

        let cosmos = stake_confirm_transfer(claim_destination(Chain::Cosmos, &rewards, vec![delegation(Chain::Cosmos, 3), delegation(Chain::Cosmos, 6), delegation(Chain::Cosmos, 0)]));
        assert_eq!((cosmos.value.clone(), claimed_validators(&cosmos)), (BigInt::from(9), 2), "claiming all names every validator with rewards and takes theirs");
        assert!(
            claim_destination(Chain::Cosmos, &rewards, vec![delegation(Chain::Cosmos, 0)]).is_none(),
            "a claim that must name validators opens nothing before any delegation has rewards"
        );
        let tron = stake_confirm_transfer(claim_destination(Chain::Tron, &rewards, vec![]));
        assert_eq!((tron.value.clone(), claimed_validators(&tron)), (BigInt::from(20), 0), "a TRON claim takes the account's rewards with no vote left");

        assert!(claim_destination(Chain::Sui, &rewards, vec![delegation(Chain::Sui, 5)]).is_none(), "a chain whose rewards cannot be claimed opens nothing");
    }

    #[test]
    fn test_the_earn_rate_prefers_the_provider_that_would_take_the_deposit() {
        assert_eq!(
            earn_apr(
                &[
                    DelegationValidator {
                        apr: 4.5,
                        ..DelegationValidator::mock_cosmos("earn")
                    },
                    DelegationValidator {
                        apr: 9.9,
                        ..DelegationValidator::mock_cosmos("earn")
                    }
                ],
                Some(1.0)
            ),
            4.5,
            "the first provider is the one that would take the deposit"
        );
        assert_eq!(
            earn_apr(
                &[DelegationValidator {
                    apr: 0.0,
                    ..DelegationValidator::mock_cosmos("earn")
                }],
                Some(1.5)
            ),
            1.5,
            "a provider quoting nothing falls back to the asset's rate"
        );
        assert_eq!(earn_apr(&[], Some(2.5)), 2.5);
        assert_eq!(earn_apr(&[], None), 0.0);
    }

    #[test]
    fn test_the_earn_rate_row_is_blank_without_a_rate() {
        assert_eq!(
            earn_apr_row(&[], Some(2.5)),
            GemListRow::Amount {
                title: GemListRowTitle::StakeApr,
                amount: GemFormattedNumber::percentage(2.5, GemPercentageStyle::Unsigned).toned(),
                info: None,
            }
        );
        assert_eq!(
            earn_apr_row(&[], None),
            GemListRow::Text {
                title: GemListRowTitle::StakeApr,
                value: String::new()
            }
        );
    }

    #[test]
    fn test_delegation_details_offer_a_claim_only_when_it_can_be_claimed() {
        let asset = Asset::from_chain(Chain::Cosmos);
        let delegation = Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 10);

        let owned = delegation_details(WalletType::Multicoin, &delegation, &asset, None, Currency::USD, vec![], &[], None, DateTime::now());
        assert!(owned.claim.is_some());
        assert!(owned.rewards.is_some());
        assert_eq!(owned.actions.iter().map(|item| item.action).collect::<Vec<_>>(), vec![GemDelegationAction::Stake, GemDelegationAction::Unstake]);
        assert_eq!(owned.header, delegation_list_row(&delegation, &asset, None, Currency::USD));

        let watched = delegation_details(WalletType::View, &delegation, &asset, None, Currency::USD, vec![], &[], None, DateTime::now());
        assert!(watched.claim.is_none(), "a watch-only wallet sees its rewards but cannot claim them");
        assert!(watched.rewards.is_some());
    }

    #[test]
    fn test_can_claim_rewards() {
        assert!(can_claim_rewards(WalletType::Multicoin, &Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 10)));
        assert!(!can_claim_rewards(WalletType::Multicoin, &Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 0)));
        for chain in Chain::stakeable() {
            let inactive = Delegation::mock_with(chain, StakeProviderType::Stake, DelegationState::Inactive, 10);
            assert_eq!(can_claim_rewards(WalletType::Multicoin, &inactive), chain.stake_config().is_some_and(|config| config.rewards_claim.is_some()), "{chain}");
        }
        assert!(!can_claim_rewards(WalletType::View, &Delegation::mock_with(Chain::Cosmos, StakeProviderType::Stake, DelegationState::Active, 10)));
        assert!(!can_claim_rewards(WalletType::Multicoin, &Delegation::mock_with(Chain::Solana, StakeProviderType::Stake, DelegationState::Active, 10)));
    }

    #[test]
    fn test_recommended_validator_prefers_configured_ids() {
        let recommended = recommended_validator_ids(Chain::Cosmos);
        assert!(!recommended.is_empty());
        let validators = vec![DelegationValidator::mock_cosmos("other"), DelegationValidator::mock_cosmos(&recommended[0])];
        assert_eq!(
            recommended_validators(Chain::Cosmos, &validators).iter().map(|validator| validator.id.as_str()).collect::<Vec<_>>(),
            vec![recommended[0].as_str()]
        );
        assert_eq!(recommended_validator(Chain::Cosmos, validators).unwrap().id, recommended[0]);
        assert_eq!(recommended_validator(Chain::Cosmos, vec![DelegationValidator::mock_cosmos("other")]).unwrap().id, "other");
        assert!(recommended_validator(Chain::Cosmos, vec![]).is_none());
    }

    #[test]
    fn test_the_picker_never_offers_or_recommends_the_validator_a_redelegate_leaves() {
        let recommended = recommended_validator_ids(Chain::Cosmos);
        let validators = vec![DelegationValidator::mock_cosmos("other"), DelegationValidator::mock_cosmos(&recommended[0])];
        let options = |from: &str| {
            validator_options(
                Chain::Cosmos,
                &GemStakeAmountInput::Redelegate {
                    delegation: Delegation::mock_with_validator(DelegationValidator::mock_cosmos(from)),
                    validator: DelegationValidator::mock_cosmos("other"),
                },
                validators.clone(),
            )
        };

        let leaving_other = options("other");
        assert_eq!(ids(&leaving_other, GemListSectionTitle::Active), vec![recommended[0].as_str()]);
        assert_eq!(ids(&leaving_other, GemListSectionTitle::Recommended), vec![recommended[0].as_str()]);

        let leaving_recommended = options(&recommended[0]);
        assert_eq!(ids(&leaving_recommended, GemListSectionTitle::Active), vec!["other"]);
        assert!(ids(&leaving_recommended, GemListSectionTitle::Recommended).is_empty());
    }

    fn ids(options: &GemGroupList, title: GemListSectionTitle) -> Vec<String> {
        options
            .groups
            .iter()
            .filter(|group| group.title == Some(GemLocalizedText::SectionTitle { title }))
            .flat_map(|group| &group.items)
            .filter_map(|item| match item {
                GemListItem::Validator { row, .. } => Some(row.validator.id.clone()),
                _ => None,
            })
            .collect()
    }

    fn selected(options: &GemGroupList) -> Vec<String> {
        options
            .groups
            .iter()
            .flat_map(|group| &group.items)
            .filter_map(|item| match item {
                GemListItem::Validator { row, is_selected: true } => Some(row.validator.id.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn test_the_picker_offers_what_each_action_can_move_to() {
        let recommended = recommended_validator_ids(Chain::Cosmos);
        let current = DelegationValidator::mock_cosmos("current");
        let inactive = DelegationValidator {
            is_active: false,
            ..DelegationValidator::mock_cosmos("inactive")
        };
        let validators = vec![current.clone(), DelegationValidator::mock_cosmos(&recommended[0]), inactive];
        let options = |input| validator_options(Chain::Cosmos, &input, validators.clone());

        let stake = options(GemStakeAmountInput::Stake { validator: current.clone() });
        assert_eq!(ids(&stake, GemListSectionTitle::Active), vec!["current", recommended[0].as_str()], "an inactive validator is not offered");
        assert_eq!(ids(&stake, GemListSectionTitle::Recommended), vec![recommended[0].as_str()]);

        let rewards = options(GemStakeAmountInput::Rewards {
            delegations: vec![Delegation::mock_with_validator(current.clone()), Delegation::mock_with_validator(DelegationValidator::mock_cosmos("second"))],
            validator: current,
        });
        assert_eq!(
            rewards.groups.iter().map(|group| group.title.clone()).collect::<Vec<_>>(),
            vec![Some(GemLocalizedText::SectionTitle { title: GemListSectionTitle::Active })],
            "a section without rows is left out"
        );
        assert_eq!(ids(&rewards, GemListSectionTitle::Active), vec!["current", "second"], "rewards are claimed from the delegations, not the network list");

        assert_eq!(selected(&stake), vec!["current"], "the current validator is the selected one");
        assert_eq!(stake.phase, GemListPhase::Rows);

        let freeze = options(GemStakeAmountInput::Freeze { resource: Resource::Bandwidth });
        assert!(freeze.groups.is_empty());
        assert_eq!(
            freeze.phase,
            GemListPhase::Empty {
                state: empty_state(GemEmptyStateKind::Validators)
            },
            "nothing to pick shows the validators empty state"
        );
    }

    #[test]
    fn test_the_amount_screen_shows_the_validator_its_input_carries() {
        let current = DelegationValidator::mock_cosmos("current");
        let other = DelegationValidator::mock_cosmos("other");
        let selected = |input| match amount_selection(Chain::Cosmos, &input) {
            GemStakeAmountSelection::Validator { validator, can_select } => Some((validator.validator.id, can_select)),
            GemStakeAmountSelection::Resource { .. } => None,
        };

        assert_eq!(selected(GemStakeAmountInput::Stake { validator: other.clone() }), Some(("other".to_string(), true)));
        assert_eq!(
            selected(GemStakeAmountInput::Redelegate {
                delegation: Delegation::mock_with_validator(current.clone()),
                validator: other.clone(),
            }),
            Some(("other".to_string(), true))
        );
        for held in [
            GemStakeAmountInput::Unstake {
                delegation: Delegation::mock_with_validator(current.clone()),
            },
            GemStakeAmountInput::Withdraw {
                delegation: Delegation::mock_with_validator(current.clone()),
            },
        ] {
            assert_eq!(selected(held), Some(("current".to_string(), false)), "the delegation's own validator, fixed");
        }
        assert_eq!(
            selected(GemStakeAmountInput::Rewards {
                delegations: vec![Delegation::mock_with_validator(current.clone())],
                validator: current.clone(),
            }),
            Some(("current".to_string(), false))
        );
        assert_eq!(
            selected(GemStakeAmountInput::Rewards {
                delegations: vec![Delegation::mock_with_validator(current), Delegation::mock_with_validator(other.clone())],
                validator: other,
            }),
            Some(("other".to_string(), true))
        );
        assert_eq!(
            amount_selection(Chain::Tron, &GemStakeAmountInput::Unfreeze { resource: Resource::Energy }),
            GemStakeAmountSelection::Resource {
                options: vec![Resource::Bandwidth, Resource::Energy],
                selected: Resource::Energy,
            }
        );
    }

    #[test]
    fn test_stake_type_carries_the_picked_validator() {
        let current = DelegationValidator::mock_cosmos("current");
        let other = DelegationValidator::mock_cosmos("other");

        let stake = GemStakeAmountInput::Stake { validator: current.clone() };
        assert_eq!(stake_type(&with_validator(&stake, other.clone())), StakeType::Stake(other.clone()));

        let redelegate = GemStakeAmountInput::Redelegate {
            delegation: Delegation::mock_with_validator(current.clone()),
            validator: other.clone(),
        };
        assert_eq!(
            stake_type(&redelegate),
            StakeType::Redelegate(RedelegateData {
                delegation: Delegation::mock_with_validator(current.clone()),
                to_validator: other.clone(),
            })
        );

        let rewards = GemStakeAmountInput::Rewards {
            delegations: vec![Delegation::mock_with_validator(current.clone()), Delegation::mock_with_validator(other.clone())],
            validator: current.clone(),
        };
        assert_eq!(stake_type(&with_validator(&rewards, other.clone())), StakeType::Rewards(vec![other.clone()]));

        let unstake = GemStakeAmountInput::Unstake {
            delegation: Delegation::mock_with_validator(current.clone()),
        };
        assert_eq!(stake_type(&with_validator(&unstake, other)), StakeType::Unstake(Delegation::mock_with_validator(current.clone())));

        let freeze = GemStakeAmountInput::Freeze { resource: Resource::Bandwidth };
        assert_eq!(stake_type(&with_resource(&freeze, Resource::Energy)), StakeType::Freeze(Resource::Energy));
        let unfreeze = GemStakeAmountInput::Unfreeze { resource: Resource::Energy };
        assert_eq!(stake_type(&with_resource(&unfreeze, Resource::Bandwidth)), StakeType::Unfreeze(Resource::Bandwidth));
        assert_eq!(with_resource(&stake, Resource::Energy), GemStakeAmountInput::Stake { validator: current });
    }

    #[test]
    fn test_merge_validators_fills_names_and_keeps_active_first() {
        let names = HashMap::from([("b".to_string(), "Bee".to_string())]);
        let mut unnamed = DelegationValidator::mock_cosmos("b");
        unnamed.name = String::new();
        let mut inactive = DelegationValidator::mock_cosmos("a");
        inactive.is_active = false;

        let merged = merge_validators(vec![DelegationValidator::mock_cosmos("a"), unnamed], vec![inactive, DelegationValidator::mock_cosmos("c")], &names);

        assert_eq!(merged.iter().map(|validator| validator.id.as_str()).collect::<Vec<_>>(), vec!["a", "b", "c"]);
        assert!(merged[0].is_active);
        assert_eq!(merged[1].name, "Bee");
    }

    #[test]
    fn test_missing_validators_become_inactive_placeholders() {
        let existing = HashMap::from([("known".to_string(), DelegationValidator::mock_cosmos("known"))]);
        let names = HashMap::from([("named".to_string(), "Named".to_string())]);

        let missing = missing_validators(
            Chain::Cosmos,
            &[
                DelegationBase::mock_with_validator("known"),
                DelegationBase::mock_with_validator("named"),
                DelegationBase::mock_with_validator("anon"),
                DelegationBase::mock_with_validator("anon"),
            ],
            &existing,
            &names,
        );

        assert_eq!(
            missing.iter().map(|validator| (validator.id.as_str(), validator.name.as_str(), validator.is_active)).collect::<Vec<_>>(),
            vec![("named", "Named", false), ("anon", "anon", false)]
        );
        assert_eq!(
            stale_delegation_ids(vec![DelegationBase::mock_with_validator("known").id(), "gone".to_string()], &[DelegationBase::mock_with_validator("known")]),
            vec!["gone"]
        );
        let applied = delegations_with_state(
            vec![DelegationBase::mock_with_validator("known"), DelegationBase::mock_with_validator("anon")],
            &HashMap::from([("anon".to_string(), inactive_validator(Chain::Cosmos, "anon".to_string(), String::new()))]),
        );
        assert_eq!(applied.iter().map(|delegation| delegation.state).collect::<Vec<_>>(), vec![DelegationState::Active, DelegationState::Inactive]);
    }

    #[test]
    fn test_validator_names_and_earn_apr() {
        let mut inactive = DelegationValidator::mock_cosmos("old");
        inactive.is_active = false;
        assert_eq!(
            stale_validator_ids(vec![DelegationValidator::mock_cosmos("kept"), DelegationValidator::mock_cosmos("gone"), inactive], &[DelegationValidator::mock_cosmos("kept")]),
            vec!["gone"]
        );

        let names = validator_address_names(&[DelegationValidator::mock_cosmos("v1")]);
        assert_eq!((names[0].address.as_str(), names[0].name.as_str(), &names[0].address_type), ("v1", "v1", &AddressType::Validator));

        let earn = earn_validators(vec![DelegationValidator::mock_cosmos("p")], 4.5);
        assert_eq!(earn[0].apr, 4.5);
    }

    #[test]
    fn test_freeze_chains_need_a_frozen_balance_before_staking() {
        assert!(requires_frozen_balance(Chain::Tron, &BigUint::ZERO));
        assert!(!requires_frozen_balance(Chain::Tron, &BigUint::from(10u32)));
        assert!(!requires_frozen_balance(Chain::Cosmos, &BigUint::ZERO));
        assert!(!requires_frozen_balance(Chain::Bitcoin, &BigUint::ZERO));
    }

    #[test]
    fn test_claiming_needs_rewards_on_a_chain_that_claims() {
        assert!(can_claim_stake_rewards(Chain::Cosmos, &BigUint::from(10u32)));
        assert!(!can_claim_stake_rewards(Chain::Cosmos, &BigUint::ZERO));
        assert!(!can_claim_stake_rewards(Chain::Bitcoin, &BigUint::from(10u32)));
    }

    #[test]
    fn test_earn_positions_sort_by_balance_and_carry_their_action() {
        let small = Delegation::mock_base(DelegationBase::mock_with_balance(10, 0));
        let awaiting = Delegation::mock_base(DelegationBase {
            state: DelegationState::AwaitingWithdrawal,
            ..DelegationBase::mock_with_balance(50, 0)
        });
        let view = |wallet_type| {
            earn_view(GemEarnInput {
                wallet_type,
                asset: Asset::from_chain(Chain::Ethereum),
                providers: vec![],
                delegations: vec![small.clone(), awaiting.clone()],
                asset_apr: None,
                price: None,
                currency: Currency::USD,
                state: GemLoadState::Data,
            })
        };

        let positions = view(WalletType::Multicoin).positions;
        assert_eq!(positions.iter().map(|item| item.delegation.clone()).collect::<Vec<_>>(), vec![awaiting.clone(), small.clone()]);
        assert!(!matches!(positions[0].destination, GemDelegationDestination::Details), "an awaiting withdrawal opens Withdraw");
        assert!(matches!(positions[1].destination, GemDelegationDestination::Details));
        assert!(matches!(view(WalletType::View).positions[0].destination, GemDelegationDestination::Details), "a watch wallet only opens details");
    }

    #[test]
    fn test_only_a_signing_wallet_deposits_and_it_deposits_with_the_best_provider() {
        let mut best = DelegationValidator::mock_cosmos("best");
        best.apr = 9.0;
        let mut worse = DelegationValidator::mock_cosmos("worse");
        worse.apr = 1.0;
        let mut inactive = DelegationValidator::mock_cosmos("inactive");
        inactive.is_active = false;

        let earn = |wallet_type, providers, asset_apr| {
            earn_view(GemEarnInput {
                wallet_type,
                asset: Asset::from_chain(Chain::Cosmos),
                providers,
                delegations: vec![],
                asset_apr,
                price: None,
                currency: Currency::USD,
                state: GemLoadState::Data,
            })
        };
        let deposit = |wallet_type, providers| earn(wallet_type, providers, None).deposit_provider;
        assert_eq!(deposit(WalletType::Multicoin, vec![worse.clone(), best.clone()]).map(|provider| provider.id), Some(best.id.clone()));
        assert_eq!(deposit(WalletType::View, vec![best.clone()]), None, "a watch wallet cannot deposit");
        assert_eq!(deposit(WalletType::Multicoin, vec![inactive.clone()]), None, "an inactive provider is no provider");

        let view = earn(WalletType::Multicoin, vec![worse, inactive, best.clone()], Some(1.0));
        assert_eq!(view.rate_row, earn_apr_row(&[best], Some(1.0)), "the rate comes from the provider that would take the deposit");
    }

    #[test]
    fn test_the_earn_screen_follows_the_load_state() {
        let provider = DelegationValidator::mock_cosmos("provider");
        let position = Delegation::mock_base(DelegationBase::mock_with_balance(10, 0));
        let view = |state, providers, delegations| {
            earn_view(GemEarnInput {
                wallet_type: WalletType::Multicoin,
                asset: Asset::from_chain(Chain::Ethereum),
                providers,
                delegations,
                asset_apr: None,
                price: None,
                currency: Currency::USD,
                state,
            })
        };
        let error = GemLoadState::Error {
            error: crate::services::error::GemServiceError::Offline,
        };

        assert_eq!(view(GemLoadState::Loading, vec![], vec![]).rate_row, GemListRow::Loading);
        assert_eq!(
            view(GemLoadState::Data, vec![], vec![]).rate_row,
            GemListRow::Text {
                title: GemListRowTitle::NoData,
                value: String::new(),
            }
        );
        assert_eq!(
            view(GemLoadState::Loading, vec![provider.clone()], vec![]).rate_row,
            earn_apr_row(std::slice::from_ref(&provider), None),
            "stored providers show while refreshing"
        );
        assert!(matches!(view(error.clone(), vec![], vec![]).rate_row, GemListRow::Error { .. }));
        assert_eq!(
            view(error.clone(), vec![provider.clone()], vec![]).rate_row,
            earn_apr_row(std::slice::from_ref(&provider), None),
            "stored providers keep their rate when the refresh fails"
        );

        assert_eq!(view(GemLoadState::Loading, vec![], vec![]).positions_phase, None, "nothing is empty before the first load ends");
        let empty = view(GemLoadState::Data, vec![provider.clone()], vec![]);
        assert_eq!(empty.positions_phase, Some(GemListPhase::Empty { state: empty_state(GemEmptyStateKind::Earn) }));
        assert_eq!(empty.sections, vec![GemEarnSection::Manage]);

        assert_eq!(
            view(error, vec![provider.clone()], vec![position.clone()]).positions_phase,
            Some(GemListPhase::Rows),
            "a failed refresh keeps the shown positions"
        );

        let invested = view(GemLoadState::Data, vec![provider], vec![position]);
        assert_eq!(invested.positions_phase, Some(GemListPhase::Rows));
        assert_eq!(invested.sections, vec![GemEarnSection::Manage, GemEarnSection::Positions]);
    }

    #[test]
    fn test_selectable_validators_drop_inactive_unnamed_and_system_entries_and_sort_by_apr() {
        let mut active = DelegationValidator::mock_cosmos("active");
        active.apr = 5.0;
        let mut best = DelegationValidator::mock_cosmos("best");
        best.apr = 9.0;
        let mut inactive = DelegationValidator::mock_cosmos("inactive");
        inactive.is_active = false;
        let mut unnamed = DelegationValidator::mock_cosmos("unnamed");
        unnamed.name = String::new();
        let system = DelegationValidator::mock_cosmos(DelegationValidator::SYSTEM_ID);
        let legacy_system = DelegationValidator::mock_cosmos("unstaking");

        let selectable = selectable_validators(vec![active, inactive, unnamed, system, legacy_system, best]);

        assert_eq!(selectable.iter().map(|validator| validator.id.as_str()).collect::<Vec<_>>(), vec!["best", "active"]);
    }

    #[test]
    fn test_staked_value_counts_rewards_on_delegating_chains() {
        assert_eq!(
            GemAssetBalance {
                staked: BigUint::from(100u32),
                pending: BigUint::from(20u32),
                rewards: BigUint::from(5u32),
                ..GemAssetBalance::mock()
            }
            .staked_value(Chain::Cosmos),
            GemBigUint::from(125u32)
        );
        assert_eq!(
            GemAssetBalance {
                staked: BigUint::from(100u32),
                pending: BigUint::from(20u32),
                ..GemAssetBalance::mock()
            }
            .staked_value(Chain::Cosmos),
            GemBigUint::from(120u32)
        );
        assert_eq!(
            GemAssetBalance {
                staked: BigUint::from(700u32),
                pending: BigUint::from(30u32),
                rewards: BigUint::from(3u32),
                ..GemAssetBalance::mock()
            }
            .staked_value(Chain::Solana),
            GemBigUint::from(733u32)
        );
        assert_eq!(
            GemAssetBalance {
                frozen: BigUint::from(9u32),
                locked: BigUint::from(9u32),
                staked: BigUint::from(100u32),
                ..GemAssetBalance::mock()
            }
            .staked_value(Chain::Cosmos),
            GemBigUint::from(100u32)
        );
    }

    #[test]
    fn test_unclaimed_rewards_alone_are_a_staked_position() {
        let rewards_only = GemAssetBalance {
            rewards: BigUint::from(7u32),
            ..GemAssetBalance::mock()
        };
        assert_eq!(rewards_only.staked_value(Chain::Cosmos), GemBigUint::from(7u32));
        assert!(rewards_only.shows_stake_balance(Chain::Cosmos, false));
    }

    #[test]
    fn test_staked_value_uses_the_frozen_balance_on_freeze_chains() {
        assert_eq!(
            GemAssetBalance {
                frozen: BigUint::from(40u32),
                locked: BigUint::from(60u32),
                pending: BigUint::from(10u32),
                rewards: BigUint::from(5u32),
                ..GemAssetBalance::mock()
            }
            .staked_value(Chain::Tron),
            GemBigUint::from(115u32)
        );
        assert_eq!(
            GemAssetBalance {
                frozen: BigUint::from(40u32),
                locked: BigUint::from(60u32),
                staked: BigUint::from(999u32),
                ..GemAssetBalance::mock()
            }
            .staked_value(Chain::Tron),
            GemBigUint::from(100u32)
        );
    }

    #[test]
    fn test_shows_stake_balance_when_enabled_or_holding_a_position() {
        assert!(GemAssetBalance::mock().shows_stake_balance(Chain::Cosmos, true));
        assert!(!GemAssetBalance::mock().shows_stake_balance(Chain::Cosmos, false));
        assert!(
            GemAssetBalance {
                rewards: BigUint::from(5u32),
                ..GemAssetBalance::mock()
            }
            .shows_stake_balance(Chain::Cosmos, false)
        );
        assert!(
            GemAssetBalance {
                frozen: BigUint::from(40u32),
                ..GemAssetBalance::mock()
            }
            .shows_stake_balance(Chain::Tron, false)
        );
        assert!(
            !GemAssetBalance {
                staked: BigUint::from(40u32),
                ..GemAssetBalance::mock()
            }
            .shows_stake_balance(Chain::Tron, false)
        );
        assert!(!GemAssetBalance::mock().shows_stake_balance(Chain::Bitcoin, true));
    }

    #[test]
    fn test_detail_rows_list_what_the_wallet_holds_beyond_available() {
        use GemBalanceRow::*;
        let nothing = GemAssetBalance {
            available: BigUint::from(5u32),
            ..GemAssetBalance::mock()
        };
        assert!(nothing.detail_rows(Chain::Ethereum, false).is_empty(), "only an available balance needs no breakdown");
        assert_eq!(nothing.detail_rows(Chain::Cosmos, true), vec![Staked { value: BigUint::ZERO }], "a stakeable chain offers staking before anything is staked");

        let staked = GemAssetBalance {
            available: BigUint::from(5u32),
            staked: BigUint::from(100u32),
            rewards: BigUint::from(1u32),
            reserved: BigUint::from(2u32),
            pending_unconfirmed: BigUint::from(3u32),
            ..GemAssetBalance::mock()
        };
        assert_eq!(
            staked.detail_rows(Chain::Cosmos, false),
            vec![
                Available { value: BigUint::from(5u32) },
                Staked { value: BigUint::from(101u32) },
                PendingUnconfirmed { value: BigUint::from(3u32) },
                Reserved { value: BigUint::from(2u32), url: None },
            ]
        );
        let reserved = GemAssetBalance {
            reserved: BigUint::from(2u32),
            ..GemAssetBalance::mock()
        };
        assert_eq!(
            reserved.detail_rows(Chain::Xrp, false).last(),
            Some(&Reserved {
                value: BigUint::from(2u32),
                url: account_activation_fee_url(Chain::Xrp)
            })
        );
        let earn = GemAssetBalance {
            earn: BigUint::from(7u32),
            ..GemAssetBalance::mock()
        };
        assert_eq!(earn.detail_rows(Chain::Ethereum, false).contains(&Earn { value: BigUint::from(7u32) }), EARN_OFFERED);
    }

    #[test]
    fn test_stake_balance_carries_big_integers_so_a_malformed_value_cannot_read_as_zero() {
        let _: fn(GemAssetBalance) -> (GemBigUint, GemBigUint, GemBigUint, GemBigUint, GemBigUint) = |balance| (balance.frozen, balance.locked, balance.staked, balance.pending, balance.rewards);
        assert_eq!(
            GemAssetBalance {
                staked: BigUint::from(100u32),
                pending: BigUint::from(20u32),
                rewards: BigUint::from(5u32),
                ..GemAssetBalance::mock()
            }
            .staked_value(Chain::Cosmos),
            GemBigUint::from(125u32)
        );
    }

    #[test]
    fn delegations_sort_by_balance_descending() {
        let mut small = Delegation::mock();
        small.base.balance = BigUint::from(10u64);
        let mut large = Delegation::mock();
        large.base.balance = BigUint::from(300u64);
        assert_eq!(sorted_delegations(vec![small.clone(), large.clone()]), vec![large, small]);
    }

    #[test]
    fn test_positions_keep_only_delegations_with_a_balance() {
        let held = Delegation::mock_with(Chain::Ethereum, StakeProviderType::Earn, DelegationState::Active, 0);
        let mut empty = held.clone();
        empty.base.balance = BigUint::ZERO;

        assert_eq!(positions(vec![held.clone(), empty]), vec![held]);
    }
}
