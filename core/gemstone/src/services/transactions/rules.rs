use strum::IntoEnumIterator;

use number_formatter::{BigNumberFormatter, ValueStyle};
use primitives::{
    AddressFormatStyle, AddressName, Asset, AssetId, AssetPrice, AssetType, BlockExplorerLink, Chain, ChainAsset, Currency, OptionStringExt, PerpetualDirection, Price, SupportAttachment, Transaction, TransactionDirection,
    TransactionExtended, TransactionListItem, TransactionNFTTransferMetadata, TransactionResourceTypeMetadata, TransactionState, TransactionSwapMetadata, TransactionType, TransactionWalletConnectMetadata, TransactionsFilter,
    TransferDataOutputAction, WalletType,
};

use super::model::{
    GemAmountSign, GemHeaderAmount, GemSwapAgain, GemSwapProgress, GemSwapProgressRow, GemSwapProgressStep, GemTransactionAmount, GemTransactionBadge, GemTransactionDetailItem, GemTransactionDetailRow, GemTransactionDetailRows,
    GemTransactionDetails, GemTransactionFeeRow, GemTransactionFilter, GemTransactionHeader, GemTransactionHeaderAction, GemTransactionHeaderKind, GemTransactionParticipantRole, GemTransactionRow, GemTransactionRowSubtitle,
    GemTransactionRowValue, GemTransactionStateTone, GemTransactionStatus, GemTransactionSubtitle, GemTransactionTitle, GemTransactionValue,
};
use crate::address_formatter::format_address;
use crate::config::image::GemImage;
use crate::duration_formatter::estimated_duration_parts;
use crate::formatted_number::{GemFormattedNumber, GemValueTone};
use crate::models::asset::wallet_default_assets;
use crate::models::custom_types::GemBigUint;
use crate::models::list::{GemAddressRow, GemGroup, GemInfoTopic, GemListItem, GemListRow, GemListRowIcon, GemListRowTitle, GemRowAction};
use crate::precision::GemCurrencyStyle;
use crate::services::assets::icon::asset_icon;
use crate::services::assets::icon::{GemAssetIcon, GemAssetIconImage};
use crate::services::assets::rules::{fee_amount, fiat_amount_of};
use crate::services::collections::unique;
use crate::services::localization::GemLocalizedText;
use crate::services::perpetual::rules as perpetual_rules;
use crate::services::swap::model::GemSwapRate;
use crate::services::swap::rules as swap_rules;
use crate::services::transfer::GemRecipient;
use swapper::ProviderType as SwapperProviderType;

fn transaction_filter(transaction_type: &TransactionType) -> GemTransactionFilter {
    match transaction_type {
        TransactionType::Transfer | TransactionType::TransferNFT => GemTransactionFilter::Transfers,
        TransactionType::Swap | TransactionType::TokenApproval => GemTransactionFilter::Swaps,
        TransactionType::StakeDelegate
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRewards
        | TransactionType::StakeRedelegate
        | TransactionType::StakeWithdraw
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze
        | TransactionType::EarnDeposit
        | TransactionType::EarnWithdraw => GemTransactionFilter::Stake,
        TransactionType::SmartContractCall => GemTransactionFilter::SmartContract,
        TransactionType::PerpetualOpenPosition | TransactionType::PerpetualClosePosition | TransactionType::PerpetualModifyPosition => GemTransactionFilter::Perpetuals,
        TransactionType::AssetActivation => GemTransactionFilter::Others,
    }
}

fn filter_transaction_types(filter: GemTransactionFilter) -> Vec<TransactionType> {
    TransactionType::all().into_iter().filter(|transaction_type| transaction_filter(transaction_type) == filter).collect()
}

pub fn pending_transactions(transactions: &[Transaction]) -> Vec<Transaction> {
    transactions.iter().filter(|transaction| !transaction.state.is_completed()).cloned().collect()
}

pub fn transaction_asset_ids(transactions: &[Transaction]) -> Vec<AssetId> {
    unique(transactions.iter().flat_map(Transaction::associated_asset_ids))
}

pub fn row(item: &TransactionListItem) -> GemTransactionRow {
    let transaction = &item.transaction;
    let value = row_value(item, transaction_value(transaction));
    GemTransactionRow {
        icon: row_icon(item),
        id: transaction.id.clone(),
        asset: item.asset.clone(),
        transaction_type: transaction.transaction_type.clone(),
        direction: transaction.direction.clone(),
        state: transaction.state,
        created_at: transaction.created_at,
        status: status(transaction.state),
        title: transaction_title(transaction),
        subtitle: row_subtitle(item),
        value_tone: value_tone(&value),
        value,
        equivalent_value: row_value(item, transaction_equivalent_value(transaction)),
        badge: badge(&transaction.transaction_type, &transaction.direction),
    }
}

fn row_icon(item: &TransactionListItem) -> GemAssetIcon {
    let icon = asset_icon(&item.asset.id);
    match item.transaction.nft_asset_id() {
        Some(asset_id) => GemAssetIcon {
            image: GemAssetIconImage::Remote {
                url: GemImage::NftAsset { asset_id: asset_id.to_string() }.url(),
            },
            badge: None,
            ..icon
        },
        None => icon,
    }
}

pub fn badge(transaction_type: &TransactionType, direction: &TransactionDirection) -> GemTransactionBadge {
    match transaction_type {
        TransactionType::Transfer | TransactionType::TransferNFT | TransactionType::SmartContractCall => match direction {
            TransactionDirection::Incoming => GemTransactionBadge::Incoming,
            TransactionDirection::Outgoing | TransactionDirection::SelfTransfer => GemTransactionBadge::Outgoing,
        },
        TransactionType::Swap
        | TransactionType::TokenApproval
        | TransactionType::StakeDelegate
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRewards
        | TransactionType::StakeRedelegate
        | TransactionType::StakeWithdraw
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze
        | TransactionType::AssetActivation
        | TransactionType::PerpetualOpenPosition
        | TransactionType::PerpetualClosePosition
        | TransactionType::PerpetualModifyPosition
        | TransactionType::EarnDeposit
        | TransactionType::EarnWithdraw => GemTransactionBadge::Asset,
    }
}

pub fn participant(extended: &TransactionExtended, link: impl FnOnce(&str) -> BlockExplorerLink) -> Option<GemAddressRow> {
    let transaction = &extended.transaction;
    let (role, address) = transaction_participant(transaction)?;
    let name = address_name(&extended.from_address, &extended.to_address, &address);
    let can_add_contact = name.is_none() && matches!(transaction.transaction_type, TransactionType::Transfer | TransactionType::TransferNFT);
    Some(GemAddressRow {
        contact: can_add_contact.then(|| GemRecipient {
            address: address.clone(),
            name: None,
            memo: contact_memo(transaction),
            references: vec![],
        }),
        is_selectable: true,
        ..GemAddressRow::new(
            GemLocalizedText::ParticipantRole { role },
            transaction.asset_id.chain,
            address.clone(),
            name.as_ref().map(|name| name.name.as_str()),
            &link(&address),
            AddressFormatStyle::Medium,
        )
    })
}

fn memo(transaction: &Transaction) -> Option<String> {
    match transaction.transaction_type {
        TransactionType::Transfer | TransactionType::TransferNFT => transaction.memo.clone().non_empty(),
        TransactionType::Swap
        | TransactionType::TokenApproval
        | TransactionType::StakeDelegate
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRewards
        | TransactionType::StakeRedelegate
        | TransactionType::StakeWithdraw
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze
        | TransactionType::AssetActivation
        | TransactionType::SmartContractCall
        | TransactionType::PerpetualOpenPosition
        | TransactionType::PerpetualClosePosition
        | TransactionType::PerpetualModifyPosition
        | TransactionType::EarnDeposit
        | TransactionType::EarnWithdraw => None,
    }
}

fn contact_memo(transaction: &Transaction) -> Option<String> {
    match transaction.direction {
        TransactionDirection::Incoming => None,
        TransactionDirection::Outgoing | TransactionDirection::SelfTransfer => transaction.memo.clone().non_empty(),
    }
}

pub fn detail_rows(extended: &TransactionExtended, wallet_type: WalletType, participant: Option<GemAddressRow>, explorer: BlockExplorerLink, currency: Currency) -> GemTransactionDetailRows {
    let transaction = &extended.transaction;
    let details = details(extended, wallet_type);
    let fee = GemTransactionAmount {
        asset: extended.fee_asset.clone(),
        value: transaction.fee.clone(),
        sign: GemAmountSign::None,
        price: asset_price(extended.fee_price.as_ref(), &extended.fee_asset.id),
    };
    GemTransactionDetailRows {
        id: transaction.id.clone(),
        asset: extended.asset.clone(),
        transaction_type: transaction.transaction_type.clone(),
        direction: transaction.direction.clone(),
        state: transaction.state,
        created_at: transaction.created_at,
        status: status(transaction.state),
        title: transaction_title(transaction),
        header: header(extended, &currency),
        header_action: header_action(transaction),
        swap_progress: details.swap_progress,
        swap_again: details.swap_again,
        estimated_confirmation_seconds: details.estimated_confirmation_seconds,
        participant,
        provider_name: details.provider_name,
        provider_contract: transaction.contract.clone().non_empty(),
        memo: memo(transaction),
        resource: resource(transaction),
        rate: swap_rate(extended),
        pnl: details.pnl.map(GemFormattedNumber::signed_usd),
        price: details.price.map(|price| perpetual_rules::display_price(&extended.asset, price)),
        fee_row: fee_row(&fee, currency),
        fee,
        support: support(extended),
        explorer,
    }
}

fn support(extended: &TransactionExtended) -> Option<SupportAttachment> {
    match extended.transaction.state {
        TransactionState::Failed | TransactionState::Reverted | TransactionState::Refunded => Some(SupportAttachment::Transaction(TransactionListItem {
            transaction: extended.transaction.clone(),
            asset: extended.asset.clone(),
            assets: extended.assets.clone(),
            from_address: extended.from_address.clone(),
            to_address: extended.to_address.clone(),
        })),
        TransactionState::Pending | TransactionState::InTransit | TransactionState::Confirmed => None,
    }
}

fn fee_row(fee: &GemTransactionAmount, currency: Currency) -> GemTransactionFeeRow {
    let value = num_bigint::BigInt::from(fee.value.clone());
    let display = fee_amount(&fee.asset, &value, fee.price.as_ref().map(|price| price.price), currency);
    GemTransactionFeeRow {
        title: GemListRowTitle::NetworkFee,
        text: display.text(),
        fee: display,
        info: GemInfoTopic::NetworkFee { asset: fee.asset.clone() },
    }
}

pub fn detail_sections(rows: &GemTransactionDetailRows) -> Vec<GemGroup> {
    use GemTransactionDetailRow::*;
    let list = |id: &str, row: GemListRow| detail_item(id, Row { row });
    let details = [
        Some(list(
            "date",
            GemListRow::Date {
                title: GemListRowTitle::Date,
                date: rows.created_at,
            },
        )),
        Some(list("status", status_row(rows))),
        rows.estimated_confirmation_seconds.and_then(|seconds| estimated_duration_parts(i64::from(seconds))).map(|parts| {
            list(
                "estimated_confirmation",
                GemListRow::Duration {
                    title: GemListRowTitle::EstimatedConfirmation,
                    parts,
                    info: Some(GemInfoTopic::EstimatedConfirmation { chain: rows.asset.chain() }),
                    estimate: true,
                },
            )
        }),
        rows.participant.clone().map(|row| detail_item("participant", Participant { row })),
        rows.memo.clone().non_empty().map(|memo| list("memo", GemListRow::memo(memo.clone(), Some(memo)))),
        rows.resource.map(|resource| {
            list(
                "resource",
                GemListRow::Label {
                    title: GemListRowTitle::Resource,
                    text: GemLocalizedText::Resource { resource },
                    tone: GemValueTone::Plain,
                    info: None,
                    progress: false,
                },
            )
        }),
        rows.rate.clone().map(|rate| {
            list(
                "rate",
                GemListRow::Rate {
                    title: GemListRowTitle::Rate,
                    rate: rate.direct,
                    inverse: Some(rate.inverse),
                },
            )
        }),
        Some(list(
            "network",
            GemListRow::Network {
                title: GemListRowTitle::Network,
                chain: rows.asset.chain(),
                name: ChainAsset::from_chain(rows.asset.chain()).network_name,
            },
        )),
        rows.provider_name.clone().map(|name| {
            list(
                "provider",
                GemListRow::Provider {
                    title: GemListRowTitle::Provider,
                    name,
                    contract: rows.provider_contract.clone(),
                },
            )
        }),
        rows.pnl.clone().map(|pnl| {
            list(
                "pnl",
                GemListRow::Amount {
                    title: GemListRowTitle::Pnl,
                    amount: pnl,
                    info: None,
                },
            )
        }),
        rows.price.clone().map(|price| {
            list(
                "price",
                GemListRow::Amount {
                    title: GemListRowTitle::Price,
                    amount: price,
                    info: None,
                },
            )
        }),
    ];
    [
        ("header", vec![detail_item("header", Header { header: rows.header.clone() })]),
        ("swap_progress", rows.swap_progress.clone().map(|progress| detail_item("swap_progress", SwapProgress { progress })).into_iter().collect()),
        (
            "swap_again",
            rows.swap_again.clone().map(|swap| detail_item("swap_again", SwapAgain { title: GemLocalizedText::SwapAgain, swap })).into_iter().collect(),
        ),
        ("details", details.into_iter().flatten().collect()),
        ("fee", vec![detail_item("fee", Fee { row: fee_list_row(&rows.fee_row) })]),
        (
            "explorer",
            std::iter::once(list("explorer", GemListRow::explorer(&rows.explorer)))
                .chain(rows.support.clone().map(|attachment| detail_item("support", Support { row: support_row(), attachment })))
                .collect(),
        ),
    ]
    .into_iter()
    .filter(|(_, items)| !items.is_empty())
    .map(|(id, items)| GemGroup::with_title(id.to_string(), None, items.into_iter().map(|item| GemListItem::TransactionDetail { item }).collect()))
    .collect()
}

fn support_row() -> GemListRow {
    GemListRow::Link {
        title: GemListRowTitle::Support,
        value: None,
        icon: GemListRowIcon::None,
        action: GemRowAction::Support,
    }
}

fn detail_item(id: &str, row: GemTransactionDetailRow) -> GemTransactionDetailItem {
    GemTransactionDetailItem { id: id.to_string(), row }
}

fn fee_list_row(fee: &GemTransactionFeeRow) -> GemListRow {
    GemListRow::Lines {
        title: fee.title,
        lines: [Some(GemLocalizedText::Number { number: fee.text.value.clone() }), fee.text.extra.clone()].into_iter().flatten().collect(),
        info: Some(fee.info.clone()),
    }
}

fn status_icon(rows: &GemTransactionDetailRows) -> GemAssetIcon {
    let icon = asset_icon(&rows.asset.id);
    match &rows.header {
        GemTransactionHeader::Nft { image_url, .. } => GemAssetIcon {
            image: GemAssetIconImage::Remote { url: image_url.clone() },
            badge: None,
            ..icon
        },
        _ => icon,
    }
}

fn status_row(rows: &GemTransactionDetailRows) -> GemListRow {
    GemListRow::Label {
        title: GemListRowTitle::Status,
        text: GemLocalizedText::TransactionState { state: rows.state },
        tone: match rows.status.tone {
            GemTransactionStateTone::Pending | GemTransactionStateTone::Refunded => GemValueTone::Warning,
            GemTransactionStateTone::Success => GemValueTone::Positive,
            GemTransactionStateTone::Error => GemValueTone::Negative,
        },
        info: Some(GemInfoTopic::TransactionStatus {
            state: rows.state,
            tone: rows.status.tone,
            icon: status_icon(rows),
        }),
        progress: rows.status.shows_progress,
    }
}

fn row_subtitle(item: &TransactionListItem) -> GemTransactionRowSubtitle {
    match transaction_subtitle(&item.transaction) {
        GemTransactionSubtitle::None => GemTransactionRowSubtitle::None,
        GemTransactionSubtitle::ToAddress { address } => GemTransactionRowSubtitle::ToAddress {
            participant: participant_name(item, &address),
        },
        GemTransactionSubtitle::FromAddress { address } => GemTransactionRowSubtitle::FromAddress {
            participant: participant_name(item, &address),
        },
        GemTransactionSubtitle::ToResource { resource } => GemTransactionRowSubtitle::ToResource { resource },
        GemTransactionSubtitle::FromResource { resource } => GemTransactionRowSubtitle::FromResource { resource },
        GemTransactionSubtitle::Price { value } => GemTransactionRowSubtitle::Price {
            price: perpetual_rules::display_price(&item.asset, value),
        },
    }
}

pub fn status(state: TransactionState) -> GemTransactionStatus {
    let tone = match state {
        TransactionState::Pending | TransactionState::InTransit => GemTransactionStateTone::Pending,
        TransactionState::Confirmed => GemTransactionStateTone::Success,
        TransactionState::Failed | TransactionState::Reverted => GemTransactionStateTone::Error,
        TransactionState::Refunded => GemTransactionStateTone::Refunded,
    };
    GemTransactionStatus {
        tone,
        shows_badge: state != TransactionState::Confirmed,
        shows_progress: tone == GemTransactionStateTone::Pending,
    }
}

fn participant_name(item: &TransactionListItem, address: &str) -> String {
    address_name(&item.from_address, &item.to_address, address)
        .map(|name| name.name)
        .unwrap_or_else(|| format_address(address, Some(item.transaction.asset_id.chain), AddressFormatStyle::Short))
}

fn value_tone(value: &GemTransactionRowValue) -> GemValueTone {
    match value {
        GemTransactionRowValue::Number { number } => match number.tone {
            GemValueTone::Positive => GemValueTone::Positive,
            GemValueTone::Negative => GemValueTone::Negative,
            GemValueTone::Neutral | GemValueTone::Plain | GemValueTone::Warning => GemValueTone::Plain,
        },
        GemTransactionRowValue::None | GemTransactionRowValue::AssetSymbol { .. } => GemValueTone::Plain,
    }
}

fn amount_value(sign: GemAmountSign, value: &GemBigUint, asset: &Asset) -> GemTransactionRowValue {
    GemTransactionRowValue::Number {
        number: sign.amount(value, asset, ValueStyle::Short),
    }
}

fn row_value(item: &TransactionListItem, value: GemTransactionValue) -> GemTransactionRowValue {
    let transaction = &item.transaction;
    let swap_value = |leg: SwapLeg, sign: GemAmountSign| swap_leg_value(transaction, &item.asset, &item.assets, leg).map_or(GemTransactionRowValue::None, |(asset, value)| amount_value(sign, &value, &asset));
    match value {
        GemTransactionValue::None => GemTransactionRowValue::None,
        GemTransactionValue::AssetSymbol => GemTransactionRowValue::AssetSymbol { asset: item.asset.clone() },
        GemTransactionValue::Amount { sign } => amount_value(sign, &transaction.value, &item.asset),
        GemTransactionValue::SwapReceived => swap_value(SwapLeg::To, GemAmountSign::Incoming),
        GemTransactionValue::SwapSpent => swap_value(SwapLeg::From, GemAmountSign::Outgoing),
        GemTransactionValue::PerpetualNotional => perpetual_collateral_asset()
            .map(|asset| BigNumberFormatter::f64_value(&transaction.value, asset.decimals))
            .map_or(GemTransactionRowValue::None, |value| GemTransactionRowValue::Number { number: GemFormattedNumber::usd(value) }),
        GemTransactionValue::PerpetualPnl { value } => GemTransactionRowValue::Number {
            number: GemFormattedNumber::signed_usd(value),
        },
    }
}

pub fn header_amount(amount: GemTransactionAmount, style: ValueStyle, currency: &Currency, shows_fiat: bool) -> GemHeaderAmount {
    GemHeaderAmount {
        amount: amount.sign.amount(&amount.value, &amount.asset, style),
        fiat: fiat_amount_of(&amount.asset, &amount.value, amount.price.map(|price| price.price), currency.clone(), GemCurrencyStyle::Currency).filter(|_| shows_fiat),
        icon: asset_icon(&amount.asset.id),
        asset: amount.asset,
    }
}

fn header(extended: &TransactionExtended, currency: &Currency) -> GemTransactionHeader {
    let transaction = &extended.transaction;
    let amount = |shows_fiat: bool| GemTransactionHeader::amount(header_amount(transaction_amount(extended, value_sign(transaction)), ValueStyle::Auto, currency, shows_fiat));
    match header_kind(transaction) {
        GemTransactionHeaderKind::Amount { shows_fiat } => amount(shows_fiat),
        GemTransactionHeaderKind::Swap => match (swap_leg(extended, SwapLeg::From, GemAmountSign::None), swap_leg(extended, SwapLeg::To, GemAmountSign::None)) {
            (Some(from), Some(to)) => GemTransactionHeader::Swap {
                from: header_amount(from, ValueStyle::Auto, currency, true),
                to: header_amount(to, ValueStyle::Auto, currency, true),
            },
            _ => amount(true),
        },
        GemTransactionHeaderKind::Nft => match nft_metadata(transaction) {
            Some(metadata) => GemTransactionHeader::Nft {
                image_url: GemImage::NftAsset { asset_id: metadata.asset_id.to_string() }.url(),
                name: metadata.name,
            },
            None => amount(false),
        },
        GemTransactionHeaderKind::Symbol => GemTransactionHeader::symbol(&extended.asset),
        GemTransactionHeaderKind::AssetImage => GemTransactionHeader::asset_image(&extended.asset),
    }
}

fn header_action(transaction: &Transaction) -> Option<GemTransactionHeaderAction> {
    match transaction.transaction_type {
        TransactionType::Transfer
        | TransactionType::TokenApproval
        | TransactionType::StakeDelegate
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRewards
        | TransactionType::StakeRedelegate
        | TransactionType::StakeWithdraw
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze => Some(GemTransactionHeaderAction::Asset { asset_id: transaction.asset_id.clone() }),
        TransactionType::TransferNFT => transaction.nft_asset_id().map(|asset_id| GemTransactionHeaderAction::Nft { asset_id }),
        TransactionType::Swap => transaction.swap_metadata().map(|metadata| GemTransactionHeaderAction::Swap {
            from_asset_id: metadata.from_asset,
            to_asset_id: metadata.to_asset,
        }),
        TransactionType::PerpetualOpenPosition | TransactionType::PerpetualClosePosition | TransactionType::PerpetualModifyPosition => Some(GemTransactionHeaderAction::Perpetual { asset_id: transaction.asset_id.clone() }),
        TransactionType::SmartContractCall | TransactionType::AssetActivation | TransactionType::EarnDeposit | TransactionType::EarnWithdraw => None,
    }
}

fn swap_rate(extended: &TransactionExtended) -> Option<GemSwapRate> {
    let from = swap_leg(extended, SwapLeg::From, GemAmountSign::None)?;
    let to = swap_leg(extended, SwapLeg::To, GemAmountSign::None)?;
    swap_rules::swap_rate(&from.asset, &from.value, &to.asset, &to.value)
}

enum SwapLeg {
    From,
    To,
}

fn swap_leg_value(transaction: &Transaction, asset: &Asset, assets: &[Asset], leg: SwapLeg) -> Option<(Asset, GemBigUint)> {
    let metadata = transaction.swap_metadata()?;
    let (asset_id, value) = match leg {
        SwapLeg::From => (metadata.from_asset, metadata.from_value),
        SwapLeg::To => (metadata.to_asset, metadata.to_value),
    };
    let asset = assets.iter().chain([asset]).find(|asset| asset.id == asset_id)?.clone();
    Some((asset, value))
}

fn swap_leg(extended: &TransactionExtended, leg: SwapLeg, sign: GemAmountSign) -> Option<GemTransactionAmount> {
    let (asset, value) = swap_leg_value(&extended.transaction, &extended.asset, &extended.assets, leg)?;
    let price = extended.prices.iter().find(|price| price.asset_id == asset.id && price.has_price()).cloned();
    Some(GemTransactionAmount { asset, value, sign, price })
}

fn transaction_amount(extended: &TransactionExtended, sign: GemAmountSign) -> GemTransactionAmount {
    GemTransactionAmount {
        asset: extended.asset.clone(),
        value: extended.transaction.value.clone(),
        sign,
        price: asset_price(extended.price.as_ref(), &extended.asset.id),
    }
}

fn value_sign(transaction: &Transaction) -> GemAmountSign {
    match transaction_value(transaction) {
        GemTransactionValue::Amount { sign } => sign,
        _ => GemAmountSign::None,
    }
}

fn asset_price(price: Option<&Price>, asset_id: &AssetId) -> Option<AssetPrice> {
    price
        .map(|price| AssetPrice {
            asset_id: asset_id.clone(),
            price: price.price,
            price_change_percentage_24h: price.price_change_percentage_24h,
            updated_at: price.updated_at,
        })
        .filter(AssetPrice::has_price)
}

fn address_name(from_address: &Option<AddressName>, to_address: &Option<AddressName>, address: &str) -> Option<AddressName> {
    [from_address.as_ref(), to_address.as_ref()].into_iter().flatten().find(|name| name.address == address).cloned()
}

fn perpetual_collateral_asset() -> Option<Asset> {
    wallet_default_assets(Chain::HyperCore).into_iter().find(|asset| asset.asset_type == AssetType::PERPETUAL)
}

fn nft_metadata(transaction: &Transaction) -> Option<TransactionNFTTransferMetadata> {
    let metadata = transaction.metadata.clone()?;
    serde_json::from_value::<TransactionNFTTransferMetadata>(metadata).ok()
}

fn transaction_title(transaction: &Transaction) -> GemTransactionTitle {
    match transaction.transaction_type {
        TransactionType::Transfer | TransactionType::TransferNFT => transfer_title(transaction),
        TransactionType::SmartContractCall => GemTransactionTitle::SmartContract,
        TransactionType::Swap => GemTransactionTitle::Swap,
        TransactionType::TokenApproval => GemTransactionTitle::Approve,
        TransactionType::StakeDelegate => GemTransactionTitle::Stake,
        TransactionType::StakeUndelegate => GemTransactionTitle::Unstake,
        TransactionType::StakeRedelegate => GemTransactionTitle::Redelegate,
        TransactionType::StakeRewards => GemTransactionTitle::Rewards,
        TransactionType::StakeWithdraw | TransactionType::EarnWithdraw => GemTransactionTitle::Withdraw,
        TransactionType::AssetActivation => GemTransactionTitle::ActivateAsset,
        TransactionType::StakeFreeze => GemTransactionTitle::Freeze,
        TransactionType::StakeUnfreeze => GemTransactionTitle::Unfreeze,
        TransactionType::EarnDeposit => GemTransactionTitle::Earn,
        TransactionType::PerpetualOpenPosition => GemTransactionTitle::PerpetualOpen { direction: perpetual_direction(transaction) },
        TransactionType::PerpetualClosePosition => GemTransactionTitle::PerpetualClose { direction: perpetual_direction(transaction) },
        TransactionType::PerpetualModifyPosition => GemTransactionTitle::PerpetualModify,
    }
}

fn transfer_title(transaction: &Transaction) -> GemTransactionTitle {
    if transaction.state != TransactionState::Confirmed {
        return GemTransactionTitle::Transfer;
    }
    match transaction.direction {
        TransactionDirection::Incoming => GemTransactionTitle::Received,
        TransactionDirection::Outgoing | TransactionDirection::SelfTransfer => GemTransactionTitle::Sent,
    }
}

fn transaction_subtitle(transaction: &Transaction) -> GemTransactionSubtitle {
    match transaction.transaction_type {
        TransactionType::Transfer | TransactionType::TransferNFT | TransactionType::TokenApproval | TransactionType::SmartContractCall => match transaction.direction {
            TransactionDirection::Incoming => GemTransactionSubtitle::FromAddress { address: transaction.from.clone() },
            TransactionDirection::Outgoing | TransactionDirection::SelfTransfer => GemTransactionSubtitle::ToAddress { address: transaction.to.clone() },
        },
        TransactionType::StakeDelegate | TransactionType::StakeRedelegate | TransactionType::EarnDeposit => GemTransactionSubtitle::ToAddress { address: transaction.to.clone() },
        TransactionType::StakeUndelegate | TransactionType::EarnWithdraw => GemTransactionSubtitle::FromAddress { address: transaction.to.clone() },
        TransactionType::StakeFreeze => resource(transaction).map_or(GemTransactionSubtitle::None, |resource| GemTransactionSubtitle::ToResource { resource }),
        TransactionType::StakeUnfreeze => resource(transaction).map_or(GemTransactionSubtitle::None, |resource| GemTransactionSubtitle::FromResource { resource }),
        TransactionType::PerpetualOpenPosition | TransactionType::PerpetualClosePosition | TransactionType::PerpetualModifyPosition => match transaction.perpetual_metadata().map(|metadata| metadata.price).filter(|price| *price > 0.0) {
            Some(value) => GemTransactionSubtitle::Price { value },
            None => GemTransactionSubtitle::None,
        },
        TransactionType::Swap | TransactionType::StakeRewards | TransactionType::StakeWithdraw | TransactionType::AssetActivation => GemTransactionSubtitle::None,
    }
}

fn transaction_participant(transaction: &Transaction) -> Option<(GemTransactionParticipantRole, String)> {
    let role = match transaction.transaction_type {
        TransactionType::Transfer | TransactionType::TransferNFT => match transaction.direction {
            TransactionDirection::Incoming => GemTransactionParticipantRole::Sender,
            TransactionDirection::Outgoing | TransactionDirection::SelfTransfer => GemTransactionParticipantRole::Recipient,
        },
        TransactionType::TokenApproval => GemTransactionParticipantRole::Contract,
        TransactionType::SmartContractCall => match wallet_connect_metadata(transaction).map(|metadata| metadata.output_action) {
            Some(TransferDataOutputAction::Send) => GemTransactionParticipantRole::Recipient,
            Some(TransferDataOutputAction::Sign) | None => GemTransactionParticipantRole::Contract,
        },
        TransactionType::StakeDelegate => GemTransactionParticipantRole::Validator,
        TransactionType::EarnDeposit | TransactionType::EarnWithdraw => GemTransactionParticipantRole::Provider,
        TransactionType::Swap
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRedelegate
        | TransactionType::StakeRewards
        | TransactionType::StakeWithdraw
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze
        | TransactionType::AssetActivation
        | TransactionType::PerpetualOpenPosition
        | TransactionType::PerpetualClosePosition
        | TransactionType::PerpetualModifyPosition => return None,
    };
    let address = match transaction.direction {
        TransactionDirection::Incoming => &transaction.from,
        TransactionDirection::Outgoing | TransactionDirection::SelfTransfer => &transaction.to,
    };
    (!address.is_empty()).then(|| (role, address.clone()))
}

fn transaction_value(transaction: &Transaction) -> GemTransactionValue {
    match transaction.transaction_type {
        TransactionType::Swap => GemTransactionValue::SwapReceived,
        TransactionType::TokenApproval => GemTransactionValue::AssetSymbol,
        TransactionType::PerpetualOpenPosition => GemTransactionValue::PerpetualNotional,
        TransactionType::PerpetualClosePosition => match transaction.perpetual_metadata().map(|metadata| metadata.pnl).filter(|pnl| *pnl != 0.0) {
            Some(value) => GemTransactionValue::PerpetualPnl { value },
            None => GemTransactionValue::None,
        },
        TransactionType::StakeRewards | TransactionType::StakeWithdraw => GemTransactionValue::Amount { sign: GemAmountSign::Incoming },
        TransactionType::Transfer => GemTransactionValue::Amount { sign: amount_sign(&transaction.direction) },
        TransactionType::StakeDelegate
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRedelegate
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze
        | TransactionType::EarnDeposit
        | TransactionType::EarnWithdraw
        | TransactionType::AssetActivation
        | TransactionType::SmartContractCall => GemTransactionValue::Amount { sign: GemAmountSign::None },
        TransactionType::TransferNFT | TransactionType::PerpetualModifyPosition => GemTransactionValue::None,
    }
}

fn transaction_equivalent_value(transaction: &Transaction) -> GemTransactionValue {
    match transaction.transaction_type {
        TransactionType::Swap => GemTransactionValue::SwapSpent,
        _ => GemTransactionValue::None,
    }
}

fn amount_sign(direction: &TransactionDirection) -> GemAmountSign {
    match direction {
        TransactionDirection::Incoming => GemAmountSign::Incoming,
        TransactionDirection::Outgoing => GemAmountSign::Outgoing,
        TransactionDirection::SelfTransfer => GemAmountSign::None,
    }
}

fn resource(transaction: &Transaction) -> Option<primitives::Resource> {
    let metadata = transaction.metadata.clone()?;
    serde_json::from_value::<TransactionResourceTypeMetadata>(metadata).ok().map(|metadata| metadata.resource_type)
}

pub fn header_kind(transaction: &Transaction) -> GemTransactionHeaderKind {
    match transaction.transaction_type {
        TransactionType::Transfer
        | TransactionType::StakeDelegate
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRedelegate
        | TransactionType::StakeRewards
        | TransactionType::StakeWithdraw
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze
        | TransactionType::EarnDeposit
        | TransactionType::EarnWithdraw
        | TransactionType::SmartContractCall => GemTransactionHeaderKind::Amount { shows_fiat: true },
        TransactionType::Swap => match transaction.swap_metadata() {
            Some(_) => GemTransactionHeaderKind::Swap,
            None => GemTransactionHeaderKind::Amount { shows_fiat: true },
        },
        TransactionType::TransferNFT => match transaction.nft_asset_id() {
            Some(_) => GemTransactionHeaderKind::Nft,
            None => GemTransactionHeaderKind::Amount { shows_fiat: false },
        },
        TransactionType::TokenApproval => GemTransactionHeaderKind::AssetImage,
        TransactionType::AssetActivation | TransactionType::PerpetualOpenPosition | TransactionType::PerpetualClosePosition | TransactionType::PerpetualModifyPosition => GemTransactionHeaderKind::Symbol,
    }
}

pub fn details(extended: &TransactionExtended, wallet_type: WalletType) -> GemTransactionDetails {
    let transaction = &extended.transaction;
    let swap_metadata = (transaction.transaction_type == TransactionType::Swap).then(|| transaction.swap_metadata()).flatten();
    let provider = swap_metadata.as_ref().and_then(TransactionSwapMetadata::swap_provider).map(SwapperProviderType::new);
    let swap_progress = swap_progress(extended, swap_metadata.as_ref(), provider.as_ref());
    let perpetual = transaction.perpetual_metadata();
    GemTransactionDetails {
        estimated_confirmation_seconds: extended.confirmation_eta_seconds.filter(|seconds| *seconds > 0 && transaction.state == TransactionState::Pending && swap_progress.is_none()),
        swap_again: swap_again(transaction, swap_metadata.as_ref(), wallet_type),
        swap_progress,
        provider_name: provider.map(|provider| provider.name).or_else(|| swap_metadata.as_ref().and_then(|metadata| metadata.provider.clone())),
        pnl: perpetual.as_ref().map(|metadata| metadata.pnl).filter(|pnl| *pnl != 0.0),
        price: perpetual.as_ref().map(|metadata| metadata.price).filter(|price| *price > 0.0),
    }
}

fn swap_again(transaction: &Transaction, metadata: Option<&TransactionSwapMetadata>, wallet_type: WalletType) -> Option<GemSwapAgain> {
    let metadata = metadata?;
    if wallet_type == WalletType::View || transaction.state != TransactionState::Confirmed {
        return None;
    }
    Some(GemSwapAgain {
        from_asset_id: metadata.from_asset.clone(),
        to_asset_id: metadata.to_asset.clone(),
    })
}

fn swap_progress(extended: &TransactionExtended, metadata: Option<&TransactionSwapMetadata>, provider: Option<&SwapperProviderType>) -> Option<GemSwapProgress> {
    let metadata = metadata?;
    let provider = provider.filter(|provider| provider.id.is_cross_chain())?;
    let from_asset = extended.assets.iter().chain([&extended.asset]).find(|asset| asset.id == metadata.from_asset)?;
    let (transfer, swap) = match extended.transaction.state {
        TransactionState::Pending => (GemSwapProgressStep::Pending, GemSwapProgressStep::Waiting),
        TransactionState::InTransit => (GemSwapProgressStep::Completed, GemSwapProgressStep::Pending),
        TransactionState::Failed => (GemSwapProgressStep::Completed, GemSwapProgressStep::Failed),
        TransactionState::Reverted => (GemSwapProgressStep::Reverted, GemSwapProgressStep::Waiting),
        TransactionState::Refunded => (GemSwapProgressStep::Completed, GemSwapProgressStep::Refunded),
        TransactionState::Confirmed => return None,
    };
    Some(GemSwapProgress {
        transfer: GemSwapProgressRow::new(
            GemListRowTitle::Transfer,
            GemLocalizedText::AmountOnNetwork {
                amount: GemFormattedNumber::asset_amount(&metadata.from_value.clone().into(), from_asset, ValueStyle::Auto),
                network: ChainAsset::from_chain(from_asset.chain()).network_name,
            },
            transfer,
        ),
        swap: GemSwapProgressRow::new(GemListRowTitle::Swap, GemLocalizedText::Text { text: provider.name.clone() }, swap),
        is_connector_active: transfer == GemSwapProgressStep::Completed,
        eta_seconds: extended.confirmation_eta_seconds.filter(|seconds| *seconds > 0 && !extended.transaction.state.is_completed()),
    })
}

fn wallet_connect_metadata(transaction: &Transaction) -> Option<TransactionWalletConnectMetadata> {
    let metadata = transaction.metadata.clone()?;
    serde_json::from_value::<TransactionWalletConnectMetadata>(metadata).ok()
}

fn perpetual_direction(transaction: &Transaction) -> Option<PerpetualDirection> {
    transaction.perpetual_metadata().map(|metadata| metadata.direction)
}

pub const TRANSACTION_FILTERS: &[GemTransactionFilter] = &[
    GemTransactionFilter::Transfers,
    GemTransactionFilter::Swaps,
    GemTransactionFilter::Stake,
    GemTransactionFilter::SmartContract,
    GemTransactionFilter::Perpetuals,
    GemTransactionFilter::Others,
];

pub fn activity_filters(chains: Vec<Chain>, filters: Vec<GemTransactionFilter>) -> TransactionsFilter {
    let transaction_types = match filters.is_empty() {
        true => TransactionType::iter().collect(),
        false => {
            let mut types: Vec<TransactionType> = Vec::new();
            for transaction_type in filters.into_iter().flat_map(filter_transaction_types) {
                if !types.contains(&transaction_type) {
                    types.push(transaction_type);
                }
            }
            types
        }
    };
    TransactionsFilter {
        asset_id: None,
        chains,
        transaction_types,
        states: vec![],
        asset_rank_greater_than: Some(crate::models::asset::default_token_rank()),
        created_from: None,
    }
}

pub fn pending_activity_filters() -> TransactionsFilter {
    TransactionsFilter {
        states: TransactionState::pending(),
        ..activity_filters(vec![], vec![])
    }
}

#[cfg(test)]
mod tests {
    use crate::formatted_number::GemNumberNotation;
    use crate::models::list::GemRowMenuItem;

    fn detail_items(section: super::GemGroup) -> Vec<super::GemTransactionDetailItem> {
        section
            .items
            .into_iter()
            .filter_map(|item| match item {
                super::GemListItem::TransactionDetail { item } => Some(item),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn test_only_transfers_badge_their_direction() {
        use primitives::{TransactionDirection, TransactionType};

        assert_eq!(badge(&TransactionType::Transfer, &TransactionDirection::Incoming), GemTransactionBadge::Incoming);
        assert_eq!(badge(&TransactionType::TransferNFT, &TransactionDirection::SelfTransfer), GemTransactionBadge::Outgoing);
        assert_eq!(badge(&TransactionType::SmartContractCall, &TransactionDirection::Outgoing), GemTransactionBadge::Outgoing);
        assert_eq!(badge(&TransactionType::Swap, &TransactionDirection::Incoming), GemTransactionBadge::Asset);
        assert_eq!(badge(&TransactionType::StakeDelegate, &TransactionDirection::Outgoing), GemTransactionBadge::Asset);
    }

    #[test]
    fn test_the_value_tone_greens_an_incoming_amount_and_signs_a_pnl() {
        use super::super::model::{GemAmountSign, GemTransactionRowValue};
        use super::{amount_value, value_tone};
        use crate::formatted_number::{GemFormattedNumber, GemValueTone};

        let amount = |sign| amount_value(sign, &Transaction::mock().value, &Asset::from_chain(Chain::Ethereum));
        let usd = |number| GemTransactionRowValue::Number { number };
        let number_of = |value| match value {
            GemTransactionRowValue::Number { number } => number,
            _ => panic!("expected a number"),
        };

        let incoming = number_of(amount(GemAmountSign::Incoming));
        let outgoing = number_of(amount(GemAmountSign::Outgoing));
        let unsigned = number_of(amount(GemAmountSign::None));

        assert_eq!(incoming.notation, GemNumberNotation::Signed);
        assert!(incoming.value > 0.0, "an incoming amount reads positive without a second call to add the sign");
        assert_eq!(outgoing.notation, GemNumberNotation::Signed);
        assert!(outgoing.value < 0.0, "an outgoing amount carries its own minus");
        assert_eq!(unsigned.notation, GemNumberNotation::Plain);

        assert_eq!(value_tone(&amount(GemAmountSign::Incoming)), GemValueTone::Positive);
        assert_eq!(value_tone(&amount(GemAmountSign::Outgoing)), GemValueTone::Plain, "an outgoing amount is not coloured like a loss");
        assert_eq!(value_tone(&usd(GemFormattedNumber::signed_usd(12.5))), GemValueTone::Positive);
        assert_eq!(value_tone(&usd(GemFormattedNumber::signed_usd(-0.5))), GemValueTone::Negative);
        assert_eq!(value_tone(&usd(GemFormattedNumber::signed_usd(0.0))), GemValueTone::Plain);
        assert_eq!(value_tone(&usd(GemFormattedNumber::usd(10.0))), GemValueTone::Plain);
    }

    #[test]
    fn test_every_transaction_type_belongs_to_exactly_one_filter_in_list_order() {
        let filters = TRANSACTION_FILTERS;
        assert_eq!(filters.len(), 6);
        let grouped: Vec<TransactionType> = filters.iter().flat_map(|filter| filter_transaction_types(*filter)).collect();
        assert_eq!(grouped.len(), TransactionType::all().len());
        for transaction_type in TransactionType::all() {
            assert!(filter_transaction_types(transaction_filter(&transaction_type)).contains(&transaction_type));
        }
        assert_eq!(transaction_filter(&TransactionType::TokenApproval), GemTransactionFilter::Swaps);
        assert_eq!(transaction_filter(&TransactionType::EarnWithdraw), GemTransactionFilter::Stake);
        assert_eq!(transaction_filter(&TransactionType::AssetActivation), GemTransactionFilter::Others);
        assert_eq!(
            filter_transaction_types(GemTransactionFilter::Perpetuals),
            crate::constants::PERPETUAL_ACTIVITY_TYPES,
            "the perpetual screen reads this list for its activity"
        );
    }

    use super::super::model::GemSwapProgressMarker;
    use super::*;
    use primitives::{Chain, DateTime, Resource, TransactionPerpetualMetadata};

    fn signing_details(extended: &TransactionExtended) -> GemTransactionDetails {
        details(extended, WalletType::Multicoin)
    }

    #[test]
    fn test_pending_transactions_keeps_what_a_synced_wallet_still_has_to_watch() {
        use TransactionState::{Confirmed, Failed, InTransit, Pending, Reverted};

        let transactions: Vec<Transaction> = [Pending, Confirmed, InTransit, Failed, Reverted]
            .into_iter()
            .map(|state| Transaction::mock_with_state(TransactionType::Transfer, state, TransactionDirection::Outgoing))
            .collect();

        let pending: Vec<TransactionState> = pending_transactions(&transactions).into_iter().map(|transaction| transaction.state).collect();

        assert_eq!(pending, vec![Pending, InTransit], "a swap in transit is not settled yet, so the tracker keeps polling it");
    }

    #[test]
    fn test_transaction_title_reads_a_transfer_from_its_state_and_direction() {
        use TransactionDirection::{Incoming, Outgoing, SelfTransfer};
        use TransactionState::{Confirmed, Failed, InTransit, Pending};

        assert_eq!(transaction_title(&Transaction::mock_with_state(TransactionType::Transfer, Confirmed, Incoming)), GemTransactionTitle::Received);
        assert_eq!(transaction_title(&Transaction::mock_with_state(TransactionType::Transfer, Confirmed, Outgoing)), GemTransactionTitle::Sent);
        assert_eq!(transaction_title(&Transaction::mock_with_state(TransactionType::Transfer, Confirmed, SelfTransfer)), GemTransactionTitle::Sent);
        assert_eq!(transaction_title(&Transaction::mock_with_state(TransactionType::TransferNFT, Confirmed, Incoming)), GemTransactionTitle::Received);

        for state in [Pending, Failed, InTransit] {
            assert_eq!(transaction_title(&Transaction::mock_with_state(TransactionType::Transfer, state, Incoming)), GemTransactionTitle::Transfer);
        }
    }

    #[test]
    fn test_transaction_title_separates_earn_from_stake() {
        assert_eq!(
            transaction_title(&Transaction::mock_with_state(TransactionType::StakeDelegate, TransactionState::Confirmed, TransactionDirection::Outgoing)),
            GemTransactionTitle::Stake
        );
        assert_eq!(
            transaction_title(&Transaction::mock_with_state(TransactionType::EarnDeposit, TransactionState::Confirmed, TransactionDirection::Outgoing)),
            GemTransactionTitle::Earn
        );
        assert_eq!(
            transaction_title(&Transaction::mock_with_state(TransactionType::EarnWithdraw, TransactionState::Confirmed, TransactionDirection::Outgoing)),
            GemTransactionTitle::Withdraw
        );
        assert_eq!(
            transaction_title(&Transaction::mock_with_state(TransactionType::StakeWithdraw, TransactionState::Confirmed, TransactionDirection::Outgoing)),
            GemTransactionTitle::Withdraw
        );
    }

    #[test]
    fn test_transaction_title_carries_the_perpetual_direction_when_the_metadata_has_one() {
        let mut open = Transaction::mock_with_state(TransactionType::PerpetualOpenPosition, TransactionState::Confirmed, TransactionDirection::Outgoing);
        assert_eq!(transaction_title(&open), GemTransactionTitle::PerpetualOpen { direction: None });

        open.metadata = Some(
            serde_json::to_value(TransactionPerpetualMetadata {
                direction: PerpetualDirection::Short,
                ..TransactionPerpetualMetadata::mock()
            })
            .unwrap(),
        );
        assert_eq!(transaction_title(&open), GemTransactionTitle::PerpetualOpen { direction: Some(PerpetualDirection::Short) });

        let mut close = open;
        close.transaction_type = TransactionType::PerpetualClosePosition;
        assert_eq!(transaction_title(&close), GemTransactionTitle::PerpetualClose { direction: Some(PerpetualDirection::Short) });
    }

    #[test]
    fn test_transaction_subtitle_names_the_counterparty_the_row_shows() {
        use TransactionDirection::{Incoming, Outgoing};

        assert_eq!(
            transaction_subtitle(&Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, Incoming)),
            GemTransactionSubtitle::FromAddress { address: "from".to_string() }
        );
        assert_eq!(
            transaction_subtitle(&Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, Outgoing)),
            GemTransactionSubtitle::ToAddress { address: "to".to_string() }
        );
        assert_eq!(
            transaction_subtitle(&Transaction::mock_with_state(TransactionType::StakeDelegate, TransactionState::Confirmed, Outgoing)),
            GemTransactionSubtitle::ToAddress { address: "to".to_string() }
        );
        assert_eq!(
            transaction_subtitle(&Transaction::mock_with_state(TransactionType::StakeUndelegate, TransactionState::Confirmed, Outgoing)),
            GemTransactionSubtitle::FromAddress { address: "to".to_string() }
        );
        assert_eq!(transaction_subtitle(&Transaction::mock_with_state(TransactionType::Swap, TransactionState::Confirmed, Outgoing)), GemTransactionSubtitle::None);
        assert_eq!(
            transaction_subtitle(&Transaction::mock_with_state(TransactionType::StakeRewards, TransactionState::Confirmed, Incoming)),
            GemTransactionSubtitle::None
        );
    }

    #[test]
    fn test_transaction_subtitle_reads_the_resource_and_the_price_from_the_metadata() {
        let mut freeze = Transaction::mock_with_state(TransactionType::StakeFreeze, TransactionState::Confirmed, TransactionDirection::Outgoing);
        assert_eq!(transaction_subtitle(&freeze), GemTransactionSubtitle::None);

        freeze.metadata = Some(serde_json::to_value(TransactionResourceTypeMetadata::new(Resource::Energy)).unwrap());
        assert_eq!(transaction_subtitle(&freeze), GemTransactionSubtitle::ToResource { resource: Resource::Energy });

        let mut unfreeze = freeze;
        unfreeze.transaction_type = TransactionType::StakeUnfreeze;
        assert_eq!(transaction_subtitle(&unfreeze), GemTransactionSubtitle::FromResource { resource: Resource::Energy });

        let mut open = Transaction::mock_with_state(TransactionType::PerpetualOpenPosition, TransactionState::Confirmed, TransactionDirection::Outgoing);
        assert_eq!(transaction_subtitle(&open), GemTransactionSubtitle::None);

        open.metadata = Some(
            serde_json::to_value(TransactionPerpetualMetadata {
                price: 12.5,
                ..TransactionPerpetualMetadata::mock()
            })
            .unwrap(),
        );
        assert_eq!(transaction_subtitle(&open), GemTransactionSubtitle::Price { value: 12.5 });
        assert_eq!(
            row_subtitle(&TransactionListItem {
                asset: Asset::mock_perpetual(),
                ..TransactionListItem::mock_transaction(open)
            }),
            GemTransactionRowSubtitle::Price {
                price: GemFormattedNumber::usd(12.5).with_places(3)
            },
            "a fill price reads in the market's Hyperliquid places"
        );
    }

    #[test]
    fn test_header_kind_falls_back_to_an_amount_without_metadata() {
        let mut swap = Transaction::mock();
        swap.transaction_type = TransactionType::Swap;
        swap.metadata = None;
        assert_eq!(header_kind(&swap), GemTransactionHeaderKind::Amount { shows_fiat: true });
        swap.metadata = Some(
            serde_json::to_value(primitives::TransactionSwapMetadata {
                from_value: 1u32.into(),
                to_value: 1u32.into(),
                provider: None,
                ..primitives::TransactionSwapMetadata::mock()
            })
            .unwrap(),
        );
        assert_eq!(header_kind(&swap), GemTransactionHeaderKind::Swap);
        let mut approval = Transaction::mock();
        approval.transaction_type = TransactionType::TokenApproval;
        assert_eq!(header_kind(&approval), GemTransactionHeaderKind::AssetImage);
    }

    #[test]
    fn test_the_participant_reads_as_its_name_or_a_short_address() {
        let mut extended = TransactionExtended::mock();
        extended.transaction.to = "0x1f9090aaE28b8a3dCeaDf281B0F12828e676c326".to_string();
        let link = |address: &str| BlockExplorerLink::mock_with_address(address);

        let unnamed = participant(&extended, link).expect("a transfer has a participant");
        let short = format_address(&unnamed.address, Some(extended.transaction.asset_id.chain), AddressFormatStyle::Medium);
        assert_ne!(short, unnamed.address, "an unnamed participant reads short on both apps");
        assert_eq!(unnamed.text, GemLocalizedText::Text { text: short.clone() });
        assert_eq!(unnamed.short_address, None);

        let mut named = extended.clone();
        named.to_address = Some(primitives::AddressName {
            chain: extended.transaction.asset_id.chain,
            address: unnamed.address,
            name: "Binance".to_string(),
            address_type: primitives::AddressType::Address,
            status: primitives::VerificationStatus::Verified,
            image_url: None,
        });
        let named = participant(&named, link).unwrap();
        assert_eq!(named.text, GemLocalizedText::Text { text: "Binance".to_string() });
        assert_eq!(named.short_address, Some(short), "a name reveals the short address on a tap");
    }

    #[test]
    fn test_a_contact_from_a_transfer_keeps_only_the_memo_the_user_sent() {
        let contact_memo = |direction| {
            let mut extended = TransactionExtended::mock_transaction(Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, direction));
            extended.transaction.memo = Some("123456".to_string());
            participant(&extended, BlockExplorerLink::mock_with_address).and_then(|row| row.contact).and_then(|contact| contact.memo)
        };

        assert_eq!(contact_memo(TransactionDirection::Outgoing).as_deref(), Some("123456"));
        assert_eq!(contact_memo(TransactionDirection::Incoming), None, "a received memo belongs to the user's own address, not the sender's");
    }

    #[test]
    fn test_transaction_participant_names_the_role_of_the_address_the_screen_shows() {
        use GemTransactionParticipantRole::{Contract, Provider, Recipient, Sender, Validator};
        use TransactionDirection::{Incoming, Outgoing, SelfTransfer};

        let participant = |transaction_type, direction| transaction_participant(&Transaction::mock_with_state(transaction_type, TransactionState::Confirmed, direction));

        assert_eq!(participant(TransactionType::Transfer, Incoming), Some((Sender, "from".to_string())));
        assert_eq!(participant(TransactionType::Transfer, Outgoing), Some((Recipient, "to".to_string())));
        assert_eq!(participant(TransactionType::TransferNFT, SelfTransfer), Some((Recipient, "to".to_string())));
        assert_eq!(participant(TransactionType::TokenApproval, Outgoing), Some((Contract, "to".to_string())));
        assert_eq!(participant(TransactionType::StakeDelegate, Outgoing), Some((Validator, "to".to_string())));
        assert_eq!(participant(TransactionType::EarnWithdraw, Outgoing), Some((Provider, "to".to_string())));
        assert_eq!(participant(TransactionType::SmartContractCall, Outgoing), Some((Contract, "to".to_string())));
        assert_eq!(participant(TransactionType::Swap, Outgoing), None);
        assert_eq!(participant(TransactionType::StakeUndelegate, Outgoing), None);
        assert_eq!(participant(TransactionType::StakeFreeze, Outgoing), None);

        let mut send = Transaction::mock_with_state(TransactionType::SmartContractCall, TransactionState::Confirmed, Outgoing);
        send.metadata = Some(
            serde_json::to_value(TransactionWalletConnectMetadata {
                output_action: TransferDataOutputAction::Send,
            })
            .unwrap(),
        );
        assert_eq!(transaction_participant(&send), Some((Recipient, "to".to_string())));
        send.metadata = Some(
            serde_json::to_value(TransactionWalletConnectMetadata {
                output_action: TransferDataOutputAction::Sign,
            })
            .unwrap(),
        );
        assert_eq!(transaction_participant(&send), Some((Contract, "to".to_string())));

        let mut blank = Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, Outgoing);
        blank.to = String::new();
        assert_eq!(transaction_participant(&blank), None);
    }

    #[test]
    fn test_transaction_value_signs_what_the_row_shows() {
        use TransactionDirection::{Incoming, Outgoing, SelfTransfer};

        assert_eq!(
            transaction_value(&Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, Incoming)),
            GemTransactionValue::Amount { sign: GemAmountSign::Incoming }
        );
        assert_eq!(
            transaction_value(&Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, Outgoing)),
            GemTransactionValue::Amount { sign: GemAmountSign::Outgoing }
        );
        assert_eq!(
            transaction_value(&Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, SelfTransfer)),
            GemTransactionValue::Amount { sign: GemAmountSign::None }
        );
        assert_eq!(
            transaction_value(&Transaction::mock_with_state(TransactionType::StakeRewards, TransactionState::Confirmed, Outgoing)),
            GemTransactionValue::Amount { sign: GemAmountSign::Incoming }
        );
        assert_eq!(
            transaction_value(&Transaction::mock_with_state(TransactionType::StakeWithdraw, TransactionState::Confirmed, Outgoing)),
            GemTransactionValue::Amount { sign: GemAmountSign::Incoming }
        );
        assert_eq!(
            transaction_value(&Transaction::mock_with_state(TransactionType::StakeDelegate, TransactionState::Confirmed, Outgoing)),
            GemTransactionValue::Amount { sign: GemAmountSign::None }
        );
        assert_eq!(
            transaction_value(&Transaction::mock_with_state(TransactionType::TokenApproval, TransactionState::Confirmed, Outgoing)),
            GemTransactionValue::AssetSymbol
        );
        assert_eq!(transaction_value(&Transaction::mock_with_state(TransactionType::TransferNFT, TransactionState::Confirmed, Incoming)), GemTransactionValue::None);
    }

    #[test]
    fn test_transaction_value_gives_a_swap_both_legs_and_a_perpetual_close_only_a_real_pnl() {
        let mut swap = Transaction::mock_with_state(TransactionType::Swap, TransactionState::Confirmed, TransactionDirection::Outgoing);
        assert_eq!(transaction_value(&swap), GemTransactionValue::SwapReceived);
        assert_eq!(transaction_equivalent_value(&swap), GemTransactionValue::SwapSpent);

        swap.transaction_type = TransactionType::Transfer;
        assert_eq!(transaction_equivalent_value(&swap), GemTransactionValue::None);

        let mut close = Transaction::mock_with_state(TransactionType::PerpetualClosePosition, TransactionState::Confirmed, TransactionDirection::Outgoing);
        assert_eq!(transaction_value(&close), GemTransactionValue::None);

        close.metadata = Some(serde_json::to_value(TransactionPerpetualMetadata::mock()).unwrap());
        assert_eq!(transaction_value(&close), GemTransactionValue::None);

        close.metadata = Some(
            serde_json::to_value(TransactionPerpetualMetadata {
                pnl: -4.5,
                ..TransactionPerpetualMetadata::mock()
            })
            .unwrap(),
        );
        assert_eq!(transaction_value(&close), GemTransactionValue::PerpetualPnl { value: -4.5 });
    }

    #[test]
    fn test_transaction_asset_ids_includes_fee_assets_once() {
        let solana = AssetId::from_chain(Chain::Solana);
        let ethereum = AssetId::from_chain(Chain::Ethereum);
        let usdc = AssetId::from_token(Chain::Solana, "usdc");

        let mut asset_ids = transaction_asset_ids(&[
            Transaction {
                asset_id: usdc.clone(),
                fee_asset_id: solana.clone(),
                ..Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, TransactionDirection::SelfTransfer)
            },
            Transaction {
                asset_id: ethereum.clone(),
                fee_asset_id: ethereum.clone(),
                ..Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, TransactionDirection::SelfTransfer)
            },
        ]);
        asset_ids.sort_by_key(ToString::to_string);
        let mut expected = vec![usdc, solana, ethereum];
        expected.sort_by_key(ToString::to_string);

        assert_eq!(asset_ids, expected);
    }

    #[test]
    fn test_row_resolves_the_swap_legs_from_the_metadata_and_the_known_assets() {
        let item = TransactionListItem {
            assets: vec![Asset::mock_eth(), Asset::mock_btc()],
            ..TransactionListItem::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Confirmed, None))
        };

        let swap_row = row(&item);

        assert_eq!(swap_row.title, GemTransactionTitle::Swap);
        assert_eq!(
            (swap_row.value, swap_row.equivalent_value),
            (
                GemTransactionRowValue::Number {
                    number: GemFormattedNumber {
                        notation: GemNumberNotation::Signed,
                        tone: GemValueTone::Positive,
                        ..GemFormattedNumber::amount(0.00000001, Some("BTC".to_string()), ValueStyle::Short)
                    },
                },
                GemTransactionRowValue::Number {
                    number: GemFormattedNumber {
                        value: -0.000000000000000005,
                        notation: GemNumberNotation::Signed,
                        tone: GemValueTone::Plain,
                        ..GemFormattedNumber::amount(0.000000000000000005, Some("ETH".to_string()), ValueStyle::Short)
                    },
                },
            ),
            "a swap row shows both legs"
        );
        assert_eq!(
            row(&TransactionListItem::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Confirmed, None))).value,
            GemTransactionRowValue::None,
            "a leg whose asset is unknown is not shown as a number"
        );
    }

    #[test]
    fn test_status_groups_the_states_the_screens_render_alike() {
        assert_eq!(status(TransactionState::InTransit).tone, GemTransactionStateTone::Pending);
        assert_eq!(status(TransactionState::Reverted).tone, GemTransactionStateTone::Error);
        assert_eq!(status(TransactionState::Refunded).tone, GemTransactionStateTone::Refunded);
        assert!(!status(TransactionState::Confirmed).shows_badge, "a confirmed transaction carries no badge");
        assert!(status(TransactionState::Pending).shows_progress);
        assert!(!status(TransactionState::Refunded).shows_progress, "a refund is settled, so nothing spins");
    }

    #[test]
    fn test_row_shows_the_counterparty_name_when_the_wallet_knows_the_address() {
        let mut incoming = TransactionListItem::mock_transaction(Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, TransactionDirection::Incoming));
        incoming.from_address = Some(primitives::AddressName::mock("from", "Alice", primitives::AddressType::Address, primitives::VerificationStatus::Verified));
        assert_eq!(row(&incoming).subtitle, GemTransactionRowSubtitle::FromAddress { participant: "Alice".to_string() });

        let outgoing = TransactionListItem::mock_transaction(Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, TransactionDirection::Outgoing));
        assert_eq!(row(&outgoing).subtitle, GemTransactionRowSubtitle::ToAddress { participant: "to".to_string() });
        assert_eq!(
            row(&outgoing).value,
            GemTransactionRowValue::Number {
                number: GemFormattedNumber {
                    value: -0.000000000000000001,
                    notation: GemNumberNotation::Signed,
                    tone: GemValueTone::Plain,
                    ..GemFormattedNumber::amount(0.000000000000000001, Some("ETH".to_string()), ValueStyle::Short)
                },
            },
            "a transfer row shows its amount"
        );
    }

    #[test]
    fn test_row_carries_the_nft_image_and_the_perpetual_notional_in_collateral_units() {
        let mut nft = Transaction::mock_with_state(TransactionType::TransferNFT, TransactionState::Confirmed, TransactionDirection::Outgoing);
        let asset_id = primitives::NFTAssetId::new(Chain::Ethereum, "0xcontract", "7");
        nft.metadata = Some(serde_json::to_value(TransactionNFTTransferMetadata::new(asset_id.clone(), Some("Punk".to_string()))).unwrap());
        let nft_row = row(&TransactionListItem::mock_transaction(nft));
        assert!(
            matches!(&nft_row.icon.image, GemAssetIconImage::Remote { url } if url.contains(&asset_id.to_string())),
            "an nft row shows the collectible, not its chain"
        );
        assert_eq!(nft_row.value, GemTransactionRowValue::None);

        let mut open = Transaction::mock_with_state(TransactionType::PerpetualOpenPosition, TransactionState::Confirmed, TransactionDirection::Outgoing);
        open.value = 1_500_000u32.into();
        assert_eq!(
            row(&TransactionListItem::mock_transaction(open)).value,
            GemTransactionRowValue::Number { number: GemFormattedNumber::usd(1.5) },
            "the notional is the value in collateral units"
        );
    }

    #[test]
    fn test_detail_rows_build_the_header_the_participant_the_rate_and_the_fee() {
        let explorer = BlockExplorerLink::mock_with_address("tx");

        let swap = TransactionExtended {
            assets: vec![Asset::mock_eth(), Asset::mock_btc()],
            ..TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Confirmed, None))
        };
        let rows = detail_rows(&swap, WalletType::Multicoin, participant(&swap, BlockExplorerLink::mock_with_address), explorer.clone(), Currency::USD);
        match rows.header {
            GemTransactionHeader::Swap { from, to } => {
                assert_eq!((from.asset.id, to.asset.id), (AssetId::from_chain(Chain::Ethereum), AssetId::from_chain(Chain::Bitcoin)));
                assert_eq!((from.amount.notation, to.amount.notation), (GemNumberNotation::Plain, GemNumberNotation::Plain), "the header shows both legs unsigned");
            }
            other => panic!("a swap with both assets shows the swap header, got {other:?}"),
        }
        assert!(rows.rate.is_some());
        assert!(rows.participant.is_none(), "a swap names its provider, not a participant");
        let mut swap_with_memo = swap.clone();
        swap_with_memo.transaction.memo = Some("=:ETH.USDC:0x1111111111111111111111111111111111111111:0/1/0:g1:50".to_string());
        assert_eq!(
            detail_rows(&swap_with_memo, WalletType::Multicoin, None, explorer.clone(), Currency::USD).memo,
            None,
            "a swap's memo is the provider's instruction"
        );
        let mut stake = TransactionExtended::mock_transaction(Transaction::mock_with_state(TransactionType::StakeDelegate, TransactionState::Confirmed, TransactionDirection::Outgoing));
        stake.transaction.memo = Some("Stake".to_string());
        assert_eq!(detail_rows(&stake, WalletType::Multicoin, None, explorer.clone(), Currency::USD).memo, None, "a staking memo is the protocol's");
        assert_eq!(
            rows.header_action,
            Some(GemTransactionHeaderAction::Swap {
                from_asset_id: AssetId::from_chain(Chain::Ethereum),
                to_asset_id: AssetId::from_chain(Chain::Bitcoin)
            })
        );

        let mut transfer = TransactionExtended::mock_transaction(Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, TransactionDirection::Outgoing));
        transfer.transaction.memo = Some(String::new());
        let unnamed = detail_rows(&transfer, WalletType::Multicoin, participant(&transfer, BlockExplorerLink::mock_with_address), explorer.clone(), Currency::USD);
        let recipient = unnamed.participant.clone().unwrap();
        assert_eq!(
            (recipient.title, recipient.address.as_str(), recipient.contact.map(|contact| contact.address)),
            (
                GemLocalizedText::ParticipantRole {
                    role: GemTransactionParticipantRole::Recipient
                },
                "to",
                Some("to".to_string())
            )
        );
        assert!(matches!(recipient.menu.as_slice(), [_, GemRowMenuItem::Open { url, .. }] if url == "https://explorer/to"));
        assert_eq!(unnamed.memo, None, "an empty memo is not a row");
        let mut noted = transfer.clone();
        noted.transaction.memo = Some("gm".to_string());
        assert_eq!(detail_rows(&noted, WalletType::Multicoin, None, explorer.clone(), Currency::USD).memo.as_deref(), Some("gm"));
        assert_eq!((unnamed.fee.asset.id.clone(), unnamed.fee.value.clone(), unnamed.fee.sign), (transfer.fee_asset.id.clone(), 1u32.into(), GemAmountSign::None));
        assert_eq!(unnamed.fee_row.title, GemListRowTitle::NetworkFee);
        assert_eq!(unnamed.fee_row.fee.amount.unit, crate::formatted_number::GemNumberUnit::Symbol { symbol: transfer.fee_asset.symbol.clone() });
        assert_eq!(unnamed.fee_row.info, GemInfoTopic::NetworkFee { asset: transfer.fee_asset.clone() });
        assert_eq!(unnamed.fee_row.fee.fiat, None, "a fee with no price names no fiat value");
        assert_eq!(unnamed.fee_row.text.value, unnamed.fee_row.fee.amount, "a fee with no price shows its amount");
        let priced = TransactionExtended {
            fee_price: Some(Price::new(4.0, 0.0, DateTime::now(), primitives::PriceProvider::Coingecko)),
            ..transfer.clone()
        };
        let priced_fee = detail_rows(&priced, WalletType::Multicoin, None, explorer.clone(), Currency::USD).fee_row;
        let fiat = GemFormattedNumber::currency(unnamed.fee_row.fee.amount.value * 4.0, Currency::USD, crate::precision::GemCurrencyStyle::Currency);
        assert_eq!(
            priced_fee.fee,
            crate::services::assets::model::GemFeeAmount {
                amount: unnamed.fee_row.fee.amount.clone(),
                fiat: Some(fiat.clone())
            }
        );
        assert_eq!(
            priced_fee.text,
            crate::services::assets::model::GemFeeText { value: fiat.clone(), extra: None },
            "a priced fee shows only its fiat value, like confirm"
        );
        let fee_list_row = detail_sections(&detail_rows(&priced, WalletType::Multicoin, None, explorer.clone(), Currency::USD))
            .into_iter()
            .flat_map(detail_items)
            .find_map(|item| match item.row {
                GemTransactionDetailRow::Fee { row } => Some(row),
                _ => None,
            });
        assert_eq!(
            fee_list_row,
            Some(GemListRow::Lines {
                title: GemListRowTitle::NetworkFee,
                lines: vec![GemLocalizedText::Number { number: fiat }],
                info: Some(GemInfoTopic::NetworkFee { asset: transfer.fee_asset.clone() }),
            }),
            "the fee row shows the value the fee text picked and explains the fee"
        );
        assert!(matches!(unnamed.header, GemTransactionHeader::Amount { .. }));
        assert_eq!(
            unnamed.header_action,
            Some(GemTransactionHeaderAction::Asset {
                asset_id: AssetId::from_chain(Chain::Ethereum)
            })
        );

        transfer.to_address = Some(primitives::AddressName::mock("to", "Bob", primitives::AddressType::Address, primitives::VerificationStatus::Verified));
        let named_rows = detail_rows(&transfer, WalletType::Multicoin, participant(&transfer, BlockExplorerLink::mock_with_address), explorer.clone(), Currency::USD);
        let recipient = named_rows.participant.unwrap();
        assert_eq!((recipient.text, recipient.contact), (GemLocalizedText::Text { text: "Bob".to_string() }, None), "a named address is already known");

        let approval = TransactionExtended::mock_transaction(Transaction::mock_with_state(TransactionType::TokenApproval, TransactionState::Confirmed, TransactionDirection::Outgoing));
        let approval_rows = detail_rows(&approval, WalletType::Multicoin, participant(&approval, BlockExplorerLink::mock_with_address), explorer, Currency::USD);
        assert!(matches!(approval_rows.header, GemTransactionHeader::AssetImage { .. }));
        let contract = approval_rows.participant.unwrap();
        assert_eq!(
            (contract.title, contract.contact),
            (
                GemLocalizedText::ParticipantRole {
                    role: GemTransactionParticipantRole::Contract
                },
                None
            )
        );
    }

    #[test]
    fn test_detail_sections_list_only_the_rows_the_transaction_has_in_one_order() {
        let explorer = BlockExplorerLink::mock_with_address("tx");
        let rows_of = |sections: Vec<GemGroup>| sections.into_iter().map(|section| detail_items(section).into_iter().map(|item| item.id).collect::<Vec<_>>()).collect::<Vec<_>>();

        let mut transfer = TransactionExtended::mock_transaction(Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Confirmed, TransactionDirection::Outgoing));
        transfer.transaction.memo = Some("gm".to_string());
        assert_eq!(
            rows_of(detail_sections(&detail_rows(
                &transfer,
                WalletType::Multicoin,
                participant(&transfer, BlockExplorerLink::mock_with_address),
                explorer.clone(),
                Currency::USD
            ))),
            vec![vec!["header"], vec!["date", "status", "participant", "memo", "network"], vec!["fee"], vec!["explorer"]],
            "a transfer has no swap sections and shows its memo beside the recipient"
        );

        let failed = TransactionExtended::mock_transaction(Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Failed, TransactionDirection::Outgoing));
        assert_eq!(
            rows_of(detail_sections(&detail_rows(&failed, WalletType::Multicoin, None, explorer.clone(), Currency::USD))),
            vec![vec!["header"], vec!["date", "status", "network"], vec!["fee"], vec!["explorer", "support"]],
            "a failed transaction ends with support"
        );

        let sending = TransactionExtended {
            confirmation_eta_seconds: Some(90),
            ..TransactionExtended::mock_transaction(Transaction::mock_with_state(TransactionType::Transfer, TransactionState::Pending, TransactionDirection::Outgoing))
        };
        let estimate = detail_sections(&detail_rows(&sending, WalletType::Multicoin, None, explorer.clone(), Currency::USD))
            .into_iter()
            .flat_map(detail_items)
            .find_map(|item| match item.row {
                GemTransactionDetailRow::Row { row: row @ GemListRow::Duration { .. } } => Some(row),
                _ => None,
            });
        assert_eq!(
            estimate,
            Some(GemListRow::Duration {
                title: GemListRowTitle::EstimatedConfirmation,
                parts: estimated_duration_parts(90).unwrap(),
                info: Some(GemInfoTopic::EstimatedConfirmation { chain: sending.asset.chain() }),
                estimate: true,
            }),
            "a pending transfer estimates its confirmation and explains it for its network"
        );

        let pending = TransactionExtended {
            assets: vec![Asset::mock_eth(), Asset::mock_btc()],
            confirmation_eta_seconds: Some(90),
            ..TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Pending, Some("near_intents")))
        };
        assert_eq!(
            rows_of(detail_sections(&detail_rows(
                &pending,
                WalletType::Multicoin,
                participant(&pending, BlockExplorerLink::mock_with_address),
                explorer.clone(),
                Currency::USD
            ))),
            vec![vec!["header"], vec!["swap_progress"], vec!["date", "status", "rate", "network", "provider"], vec!["fee"], vec!["explorer"]],
            "a swap in flight shows its progress instead of a confirmation estimate, and its provider instead of a participant"
        );

        let confirmed = TransactionExtended {
            assets: vec![Asset::mock_eth(), Asset::mock_btc()],
            ..TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Confirmed, Some("near_intents")))
        };
        assert_eq!(
            rows_of(detail_sections(&detail_rows(
                &confirmed,
                WalletType::Multicoin,
                participant(&confirmed, BlockExplorerLink::mock_with_address),
                explorer.clone(),
                Currency::USD
            )))[1],
            vec!["swap_again"],
            "a confirmed swap offers to swap again"
        );
        assert_eq!(
            rows_of(detail_sections(&detail_rows(
                &confirmed,
                WalletType::View,
                participant(&confirmed, BlockExplorerLink::mock_with_address),
                explorer.clone(),
                Currency::USD
            )))[1],
            vec!["date", "status", "rate", "network", "provider"],
            "a watch-only wallet cannot sign, so the confirmed swap offers no swap again"
        );
        assert!(
            detail_rows(&confirmed, WalletType::Multicoin, None, explorer.clone(), Currency::USD).provider_contract.is_none(),
            "a deposit-address swap has no contract to open"
        );
        let mut routed = confirmed;
        routed.transaction.contract = Some("0xrouter".to_string());
        let routed_rows = detail_rows(&routed, WalletType::Multicoin, None, explorer.clone(), Currency::USD);
        let provider_contract = detail_sections(&routed_rows).into_iter().flat_map(detail_items).find_map(|item| match item.row {
            GemTransactionDetailRow::Row { row: GemListRow::Provider { contract, .. } } => Some(contract),
            _ => None,
        });
        assert_eq!(provider_contract, Some(Some("0xrouter".to_string())), "a router contract is the address the provider row opens");

        let mut open = TransactionExtended::mock_transaction(Transaction::mock_with_state(TransactionType::PerpetualOpenPosition, TransactionState::Confirmed, TransactionDirection::Outgoing));
        open.transaction.metadata = Some(
            serde_json::to_value(TransactionPerpetualMetadata {
                pnl: -3.5,
                price: 61.0,
                direction: PerpetualDirection::Short,
                ..TransactionPerpetualMetadata::mock()
            })
            .unwrap(),
        );
        assert_eq!(
            rows_of(detail_sections(&detail_rows(&open, WalletType::Multicoin, participant(&open, BlockExplorerLink::mock_with_address), explorer, Currency::USD)))[1],
            vec!["date", "status", "network", "pnl", "price"],
            "a perpetual has no participant and shows its pnl and price after the network"
        );

        let status = detail_items(detail_sections(&detail_rows(&transfer, WalletType::Multicoin, None, BlockExplorerLink::mock_with_address("tx"), Currency::USD)).remove(1))
            .remove(1)
            .row
            .clone();
        assert_eq!(
            status,
            GemTransactionDetailRow::Row {
                row: GemListRow::Label {
                    title: GemListRowTitle::Status,
                    text: GemLocalizedText::TransactionState { state: TransactionState::Confirmed },
                    tone: GemValueTone::Positive,
                    info: Some(GemInfoTopic::TransactionStatus {
                        state: TransactionState::Confirmed,
                        tone: GemTransactionStateTone::Success,
                        icon: asset_icon(&transfer.asset.id),
                    }),
                    progress: false,
                },
            },
            "the status reads the state in its tone and explains it"
        );
    }

    #[test]
    fn test_swap_rate_needs_both_legs_to_have_a_value() {
        let mut zero = Transaction::mock_swap_with_provider(TransactionState::Confirmed, None);
        zero.metadata = Some(
            serde_json::to_value(TransactionSwapMetadata {
                from_value: 0u32.into(),
                to_value: 1u32.into(),
                provider: None,
                ..TransactionSwapMetadata::mock()
            })
            .unwrap(),
        );
        assert!(
            swap_rate(&TransactionExtended {
                assets: vec![Asset::mock_eth(), Asset::mock_btc()],
                ..TransactionExtended::mock_transaction(zero)
            })
            .is_none()
        );
    }

    #[test]
    fn test_only_an_unsuccessful_transaction_offers_support_with_it_attached() {
        let transaction = |state| TransactionExtended::mock_transaction(Transaction::mock_with_state(TransactionType::Transfer, state, TransactionDirection::Outgoing));
        let support = |transaction: &TransactionExtended| detail_rows(transaction, WalletType::Multicoin, None, BlockExplorerLink::mock_with_address("tx"), Currency::USD).support;

        assert_eq!(
            TransactionState::iter().filter(|state| support(&transaction(*state)).is_some()).collect::<Vec<_>>(),
            vec![TransactionState::Failed, TransactionState::Reverted, TransactionState::Refunded]
        );
        let failed = transaction(TransactionState::Failed);
        assert!(matches!(support(&failed), Some(SupportAttachment::Transaction(item)) if item.transaction == failed.transaction));
    }

    #[test]
    fn test_details_show_swap_progress_only_for_an_unfinished_cross_chain_swap() {
        let pending = signing_details(&TransactionExtended {
            confirmation_eta_seconds: Some(90),
            ..TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Pending, Some("thorchain")))
        });
        let progress = pending.swap_progress.unwrap();
        assert_eq!(
            (progress.transfer.state.step, progress.swap.state.step, progress.eta_seconds),
            (GemSwapProgressStep::Pending, GemSwapProgressStep::Waiting, Some(90))
        );
        assert!(
            matches!(&progress.transfer.subtitle, GemLocalizedText::AmountOnNetwork { amount, network } if amount.value == 5e-18 && network == "Ethereum"),
            "the transfer step reads what left and on which network"
        );
        assert_eq!(
            progress.swap.subtitle,
            GemLocalizedText::Text {
                text: pending.provider_name.clone().unwrap()
            }
        );
        assert!(progress.transfer.shows_estimate && !progress.swap.shows_estimate, "the estimate shows beside the step that is moving");
        assert!(!progress.is_connector_active);
        assert_eq!(pending.estimated_confirmation_seconds, None, "the progress steps carry the eta");
        assert!(pending.swap_again.is_none());

        let in_transit = signing_details(&TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::InTransit, Some("thorchain"))))
            .swap_progress
            .unwrap();
        assert_eq!((in_transit.transfer.state.step, in_transit.swap.state.step), (GemSwapProgressStep::Completed, GemSwapProgressStep::Pending));
        assert!(in_transit.is_connector_active, "a finished transfer lights the line to the swap");
        let failed = signing_details(&TransactionExtended {
            confirmation_eta_seconds: Some(90),
            ..TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Failed, Some("thorchain")))
        })
        .swap_progress
        .unwrap();
        assert_eq!((failed.transfer.state.step, failed.swap.state.step, failed.eta_seconds), (GemSwapProgressStep::Completed, GemSwapProgressStep::Failed, None));
        let reverted = signing_details(&TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Reverted, Some("thorchain"))))
            .swap_progress
            .unwrap();
        assert_eq!((reverted.transfer.state.step, reverted.swap.state.step), (GemSwapProgressStep::Reverted, GemSwapProgressStep::Waiting));
        let refunded = signing_details(&TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Refunded, Some("thorchain"))))
            .swap_progress
            .unwrap();
        assert_eq!((refunded.transfer.state.step, refunded.swap.state.step), (GemSwapProgressStep::Completed, GemSwapProgressStep::Refunded));
        assert_eq!(
            (refunded.transfer.state.marker, refunded.swap.state.marker),
            (GemSwapProgressMarker::Check, GemSwapProgressMarker::Swap),
            "a refund reads as a swap back, not as a failure"
        );
        assert_eq!((progress.transfer.state.marker, progress.swap.state.marker), (GemSwapProgressMarker::Spinner, GemSwapProgressMarker::Dots));
        assert_eq!(failed.swap.state.marker, GemSwapProgressMarker::Cross);

        let confirmed = signing_details(&TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Confirmed, Some("thorchain"))));
        assert!(confirmed.swap_progress.is_none());
        assert_eq!(
            confirmed.swap_again,
            Some(GemSwapAgain {
                from_asset_id: AssetId::from_chain(Chain::Ethereum),
                to_asset_id: AssetId::from_chain(Chain::Bitcoin),
            })
        );
        assert!(
            details(&TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Confirmed, Some("thorchain"))), WalletType::View)
                .swap_again
                .is_none(),
            "a watch-only wallet cannot sign a swap"
        );

        let on_chain = signing_details(&TransactionExtended {
            confirmation_eta_seconds: Some(90),
            ..TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Pending, Some("uniswap_v3")))
        });
        assert!(on_chain.swap_progress.is_none());
        assert_eq!(on_chain.estimated_confirmation_seconds, Some(90));
        assert!(
            signing_details(&TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Pending, Some("hyperliquid"))))
                .swap_progress
                .is_none(),
            "a Hyperliquid spot order completes in its own action"
        );
        assert!(
            signing_details(&TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Pending, Some("hyperliquid_bridge"))))
                .swap_progress
                .is_some()
        );
        assert_eq!(
            signing_details(&TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Pending, Some("unknown"))))
                .provider_name
                .as_deref(),
            Some("unknown"),
            "an unknown provider still shows its id"
        );
        assert!(
            signing_details(&TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Pending, None)))
                .swap_progress
                .is_none()
        );
    }

    #[test]
    fn test_details_show_a_pending_eta_and_nonzero_perpetual_figures() {
        let mut transfer = TransactionExtended::mock();
        transfer.transaction.state = TransactionState::Pending;
        transfer.confirmation_eta_seconds = Some(30);
        assert_eq!(signing_details(&transfer).estimated_confirmation_seconds, Some(30));
        transfer.transaction.state = TransactionState::Confirmed;
        assert_eq!(signing_details(&transfer).estimated_confirmation_seconds, None);
        transfer.transaction.state = TransactionState::Pending;
        transfer.confirmation_eta_seconds = Some(0);
        assert_eq!(signing_details(&transfer).estimated_confirmation_seconds, None);

        let mut close = TransactionExtended::mock();
        close.transaction.transaction_type = TransactionType::PerpetualClosePosition;
        close.transaction.metadata = Some(
            serde_json::to_value(TransactionPerpetualMetadata {
                price: 0.0,
                ..TransactionPerpetualMetadata::mock()
            })
            .unwrap(),
        );
        assert_eq!((signing_details(&close).pnl, signing_details(&close).price), (None, None));
        close.transaction.metadata = Some(
            serde_json::to_value(TransactionPerpetualMetadata {
                pnl: -4.5,
                price: 12.0,
                ..TransactionPerpetualMetadata::mock()
            })
            .unwrap(),
        );
        assert_eq!((signing_details(&close).pnl, signing_details(&close).price), (Some(-4.5), Some(12.0)));
    }

    #[test]
    fn test_a_zero_stored_price_is_not_a_price() {
        let mut transfer = TransactionExtended::mock();
        let amount_price = |extended: &TransactionExtended| transaction_amount(extended, GemAmountSign::None).price.map(|price| price.price);

        transfer.price = Some(Price::new(0.0, 0.0, DateTime::now(), Default::default()));
        assert_eq!(amount_price(&transfer), None);

        transfer.price = Some(Price::new(12.0, 0.0, DateTime::now(), Default::default()));
        assert_eq!(amount_price(&transfer), Some(12.0));
    }

    #[test]
    fn test_a_zero_swap_leg_price_is_not_a_price() {
        let mut swap = TransactionExtended {
            assets: vec![Asset::mock_eth(), Asset::mock_btc()],
            ..TransactionExtended::mock_transaction(Transaction::mock_swap_with_provider(TransactionState::Confirmed, None))
        };
        let ethereum = AssetId::from_chain(Chain::Ethereum);
        let leg_price = |extended: &TransactionExtended| swap_leg(extended, SwapLeg::From, GemAmountSign::Outgoing).and_then(|amount| amount.price).map(|price| price.price);

        swap.prices = vec![AssetPrice::new(ethereum.clone(), 0.0, 0.0, DateTime::now())];
        assert_eq!(leg_price(&swap), None);

        swap.prices = vec![AssetPrice::new(ethereum, 12.0, 0.0, DateTime::now())];
        assert_eq!(leg_price(&swap), Some(12.0));
    }

    #[test]
    fn test_the_activity_screen_asks_for_every_type_until_one_is_picked() {
        let unfiltered = activity_filters(vec![], vec![]);

        assert_eq!(unfiltered.chains, vec![]);
        assert_eq!(unfiltered.transaction_types.len(), TransactionType::iter().count(), "no filter means every type, not no type filter");
        assert_eq!(unfiltered.asset_rank_greater_than, Some(crate::models::asset::default_token_rank()));
        assert_eq!(unfiltered.states, vec![], "the list shows every state");

        let swaps = activity_filters(vec![Chain::Ethereum], vec![GemTransactionFilter::Swaps]);

        assert_eq!(swaps.chains, vec![Chain::Ethereum]);
        assert_eq!(swaps.transaction_types, filter_transaction_types(GemTransactionFilter::Swaps));
    }

    #[test]
    fn test_the_pending_badge_counts_the_activity_list_while_unfinished() {
        let pending = pending_activity_filters();

        assert_eq!(pending.states, TransactionState::pending());
        assert_eq!(TransactionsFilter { states: vec![], ..pending }, activity_filters(vec![], vec![]));
    }

    #[test]
    fn test_two_filters_that_share_a_type_ask_for_it_once() {
        let filters = activity_filters(vec![], vec![GemTransactionFilter::Transfers, GemTransactionFilter::Transfers]);

        assert_eq!(filters.transaction_types, filter_transaction_types(GemTransactionFilter::Transfers));
    }
}
