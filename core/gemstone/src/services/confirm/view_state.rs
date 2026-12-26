use primitives::{AddressFormatStyle, BlockExplorerLink, Chain, Currency, OptionStringExt, PerpetualType, SimulationResult, TransactionInputType, Wallet};

use super::error::{GemConfirmError, GemConfirmErrorInfo};
use super::model::{ConfirmState, ConfirmTransaction, GemConfirmDetails, GemConfirmLoad, GemConfirmRowContent, GemConfirmRowLink, GemConfirmViewState, GemFeeAsset, GemFeeRateKind, GemNetworkFeeScreen};
use super::rules::{confirm_sections, error_info};
use super::session::ConfirmSession;
use crate::address_formatter::{format_address, name_text};
use crate::application;
use crate::fee::GemCustomFeeSession;
use crate::models::copy::address_copy;
use crate::models::list::{GemAddressRow, GemListRow, GemListRowTitle};
use crate::models::placeholder::text_or_placeholder;
use crate::services::amount::model::GemNumberFormat;
use crate::services::assets::rules::asset_text;
use crate::services::contact::model::contact_avatar;
use crate::services::localization::GemLocalizedText;
use crate::services::name::rules::names_the_user_owns;
use crate::services::perpetual::model::perpetual_confirm_details;
use crate::services::perpetual::rules::modify_row;
use crate::services::simulation::warning_rows;
use crate::services::swap::model::swap_quote_details;
use crate::services::transfer::model::{GemConfirmDestination, GemConfirmRow, GemTransferData};
use crate::services::wallet::GemKeystoreAuthentication;
use crate::services::wallet::model::wallet_row;

pub(super) fn view_state(
    session: &ConfirmSession,
    wallet: &Wallet,
    requested: Option<&SimulationResult>,
    currency: Currency,
    authentication: GemKeystoreAuthentication,
    address_url: impl Fn(Chain, String) -> BlockExplorerLink,
) -> GemConfirmViewState {
    let load = session.load();
    let transfer = &session.transfer;
    let rows = row_contents(session, wallet, currency.clone(), address_url);
    let load_error = session.load_error().cloned();
    let error_info = load_error.as_ref().and_then(|error| session_error_info(session, error, currency));
    let verification = transfer.verification();
    GemConfirmViewState {
        button: session.button().authenticated(authentication),
        fee_row: session.fee_row(),
        title: transfer.title(),
        sheet: error_info.clone().filter(|_| session.sheet().is_some()),
        sections: confirm_sections(
            rows,
            transfer.payment_message(),
            simulation_warnings(load, requested),
            load.and_then(|load| load.simulation.simulation.clone()),
            verification.is_some(),
            load_error,
            error_info,
        ),
        verification,
    }
}

pub(super) fn network_fee_screen(session: &ConfirmSession, currency: Currency, format: GemNumberFormat) -> Option<GemNetworkFeeScreen> {
    let ConfirmState { load, transaction } = session.state.as_ref()?;
    let screen = GemNetworkFeeScreen {
        fee: None,
        is_loading: session.is_loading(),
        additional_fees: vec![],
        rates: None,
        fee_asset: load.shows_fee_assets().then(|| GemFeeAsset {
            asset: load.fee_asset.clone(),
            row: load.fee_asset_row(currency.clone()),
        }),
        fee_assets: load.fee_assets.clone(),
        custom: None,
    };
    let screen = match transaction {
        Some(ConfirmTransaction { data, fee, .. }) => {
            let price = load.metadata.fee_price().map(|price| price.price);
            let rates = data.fee_rate_rows(&load.fee_asset, price, currency.clone());
            let custom = rates
                .rows
                .iter()
                .any(|row| row.kind == GemFeeRateKind::Custom)
                .then(|| GemCustomFeeSession::new(load.fee_asset.clone(), format, rates.clone(), Some(data.fee.fee.clone()), price, currency, Some(&data.fee_selection)));
            GemNetworkFeeScreen {
                fee: Some(fee.formatted.clone()),
                additional_fees: fee.additional_fees.clone(),
                rates: Some(rates),
                custom,
                ..screen
            }
        }
        None => screen,
    };
    Some(match session.picked_fee_asset().filter(|picked| picked.asset.id != load.fee_asset.id) {
        Some(picked) => screen.with_fee_asset(&picked.asset.id),
        None => screen,
    })
}

fn session_error_info(session: &ConfirmSession, error: &GemConfirmError, currency: Currency) -> Option<GemConfirmErrorInfo> {
    let prices = session.load().map(|load| load.metadata.prices.as_slice()).unwrap_or_default();
    error_info(error, prices, currency, &session.transfer.input_asset().id, &session.fee_asset().id)
}

fn simulation_warnings(load: Option<&GemConfirmLoad>, requested: Option<&SimulationResult>) -> Vec<GemListRow> {
    match load {
        Some(load) => load.simulation.warnings.clone(),
        None => warning_rows(requested.map(|simulation| simulation.warnings.as_slice()).unwrap_or_default()),
    }
}

fn row_contents(session: &ConfirmSession, wallet: &Wallet, currency: Currency, address_url: impl Fn(Chain, String) -> BlockExplorerLink) -> Vec<GemConfirmRowContent> {
    let transfer = &session.transfer;
    let load = session.load();
    let address_name = load.and_then(|load| load.address_name.as_ref());
    let asset = transfer.input_asset();
    let chain = asset.chain();
    transfer
        .confirm_rows()
        .into_iter()
        .filter_map(|row| match row {
            GemConfirmRow::App => transfer.application_short_name().map(|name| {
                let metadata = match &transfer.input_type {
                    TransactionInputType::Generic { metadata, .. } => Some(metadata),
                    _ => None,
                };
                GemConfirmRowContent::Row {
                    row: GemListRow::app(name, metadata.and_then(application::icon_url), metadata.map(|metadata| metadata.url.clone()).non_empty()),
                }
            }),
            GemConfirmRow::Sender => wallet.account(chain).map(|account| GemConfirmRowContent::Row {
                row: GemListRow::wallet(wallet_row(wallet.clone()), address_copy(chain, account.address.clone()), address_url(chain, account.address.clone())),
            }),
            GemConfirmRow::Recipient => transfer.destination().map(|destination| {
                let destination = destination.with_address_name(address_name.cloned());
                let avatar = contact_avatar(address_name, destination.name().as_deref());
                let address = destination.address();
                let short_address = format_address(&address, Some(chain), AddressFormatStyle::Medium);
                let is_named_by_user = address_name.is_some_and(|address_name| names_the_user_owns(&address_name.address_type));
                let name = name_text(destination.name(), short_address.clone(), is_named_by_user || !destination.shows_address_beside_name());
                let text = match &destination {
                    GemConfirmDestination::Resource { resource } => GemLocalizedText::Resource { resource: *resource },
                    _ => GemLocalizedText::Text { text: name.unwrap_or(short_address) },
                };
                let link = address_url(chain, address.clone());
                GemConfirmRowContent::Recipient {
                    row: GemAddressRow {
                        text,
                        avatar,
                        is_selectable: !address.is_empty(),
                        ..GemAddressRow::new(
                            GemLocalizedText::ConfirmDestination { destination: destination.clone() },
                            chain,
                            address,
                            destination.name().as_deref(),
                            &link,
                            AddressFormatStyle::Medium,
                        )
                    },
                }
            }),
            GemConfirmRow::Network => {
                let text = asset_text(&asset);
                Some(GemConfirmRowContent::Row {
                    row: GemListRow::Network {
                        title: GemListRowTitle::Network,
                        chain,
                        name: match transfer.input_type {
                            TransactionInputType::Transfer { .. } | TransactionInputType::Deposit { .. } | TransactionInputType::Withdrawal { .. } => text.network_full_name,
                            _ => text.network_name,
                        },
                    },
                })
            }
            GemConfirmRow::Memo => {
                let memo = transfer.recipient.memo.clone().filter(|memo| !memo.trim().is_empty());
                Some(GemConfirmRowContent::Row {
                    row: GemListRow::memo(text_or_placeholder(memo.as_deref()), memo),
                })
            }
            GemConfirmRow::Details => details(transfer, load, currency.clone()),
            GemConfirmRow::PaymentAsset => transfer.input_type.get_payment_invoice().map(|invoice| GemConfirmRowContent::PaymentAsset {
                title: GemListRowTitle::PayWith,
                symbol: asset.symbol.clone(),
                link: GemConfirmRowLink::new(invoice.quotes.len() > 1).closed(session.is_locked()),
                asset_ids: invoice.quotes.iter().map(|quote| quote.asset_id.clone()).collect(),
            }),
        })
        .collect()
}

fn details(transfer: &GemTransferData, load: Option<&GemConfirmLoad>, currency: Currency) -> Option<GemConfirmRowContent> {
    match &transfer.input_type {
        TransactionInputType::Swap { from_asset, to_asset, swap_data } => Some(GemConfirmRowContent::Details {
            details: GemConfirmDetails::Swap {
                details: swap_quote_details(
                    swap_data.quote.clone(),
                    from_asset.clone(),
                    to_asset.clone(),
                    load.and_then(|load| load.metadata.asset_price()).map(|price| price.price),
                    load.and_then(|load| load.metadata.price(to_asset.id.clone())).map(|price| price.price),
                    currency,
                ),
            },
        }),
        TransactionInputType::Perpetual {
            asset,
            perpetual_type: PerpetualType::Modify { data },
        } => modify_row(asset, data).map(|row| GemConfirmRowContent::Row { row }),
        TransactionInputType::Perpetual { asset, perpetual_type } => perpetual_confirm_details(asset.clone(), perpetual_type.clone()).map(|details| GemConfirmRowContent::Details {
            details: GemConfirmDetails::Perpetual { details },
        }),
        TransactionInputType::Transfer { .. }
        | TransactionInputType::Deposit { .. }
        | TransactionInputType::Withdrawal { .. }
        | TransactionInputType::Stake { .. }
        | TransactionInputType::TokenApprove { .. }
        | TransactionInputType::Generic { .. }
        | TransactionInputType::Payment { .. }
        | TransactionInputType::TransferNft { .. }
        | TransactionInputType::Account { .. }
        | TransactionInputType::Earn { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use num_bigint::BigInt;
    use primitives::known_assets::{TEMPO_BRIDGED_USDC, TEMPO_PATHUSD, TEMPO_USDT0};
    use primitives::swap::SwapData;
    use primitives::{AddressName, AddressType, ApplicationMetadata, Asset, Delegation, DelegationValidator, FeePriority, FeeRate, StakeType, SwapProvider, TransactionFee, TransferDataExtra, VerificationStatus};

    use super::super::model::{GemConfirmData, GemConfirmFee, GemConfirmFeeSelection, GemNetworkFeeChange};
    use super::*;
    use crate::models::copy::GemCopy;
    use crate::models::list::GemRowMenuItem;
    use crate::services::transfer::GemRecipient;

    fn rows(transfer: &GemTransferData, address_name: Option<AddressName>) -> Vec<GemConfirmRowContent> {
        let session = ConfirmSession {
            state: Some(ConfirmState::preloaded(GemConfirmLoad { address_name, ..GemConfirmLoad::mock() })),
            ..ConfirmSession::new(transfer)
        };
        row_contents(&session, &Wallet::mock(), Currency::USD, |chain, address| BlockExplorerLink { name: chain.to_string(), link: address })
    }

    #[test]
    fn test_the_network_fee_screen_opens_a_custom_field_only_where_a_custom_row_is_offered() {
        let format = GemNumberFormat { decimal_separator: ".".to_string() };
        let fee = GemConfirmFee::mock();
        let session = |chain: Chain, fee_selection: GemConfirmFeeSelection| {
            ConfirmSession::mock().loaded(ConfirmState {
                load: GemConfirmLoad {
                    fee_asset: Asset::from_chain(chain),
                    ..GemConfirmLoad::mock()
                },
                transaction: Some(ConfirmTransaction {
                    data: GemConfirmData {
                        fee_rates: vec![FeeRate::mock(FeePriority::Normal, 10), FeeRate::mock(FeePriority::Fast, 25)],
                        fee_selection,
                        ..GemConfirmData::mock(chain, TransactionInputType::Transfer { asset: Asset::from_chain(chain) })
                    },
                    fee: fee.clone(),
                    ..ConfirmTransaction::mock()
                }),
            })
        };

        let picked = network_fee_screen(
            &session(
                Chain::Bitcoin,
                GemConfirmFeeSelection::Custom {
                    base_fee: None,
                    rate: Some(BigInt::from(25)),
                },
            ),
            Currency::USD,
            format.clone(),
        )
        .unwrap();
        assert_eq!(picked.fee, Some(fee.formatted.clone()));
        assert_eq!(picked.custom.map(|custom| custom.rate.input), Some("2.5".to_string()), "a picked custom rate reopens in the field");

        let preset = network_fee_screen(&session(Chain::Solana, GemConfirmFeeSelection::Priority { priority: FeePriority::Normal }), Currency::USD, format).unwrap();
        assert!(preset.rates.is_some());
        assert!(preset.custom.is_none(), "no custom row, no custom field");
        assert!(preset.fee_asset.is_none(), "one fee asset is nothing to pick");
    }

    #[test]
    fn test_a_fee_change_shows_on_the_screen_before_it_is_saved() {
        let priority = |priority| GemNetworkFeeChange::selection(GemConfirmFeeSelection::Priority { priority });
        let confirm_data = GemConfirmData::mock(Chain::Tempo, TransactionInputType::Transfer { asset: TEMPO_USDT0.clone() });
        let session = ConfirmSession::mock().loaded(ConfirmState {
            load: GemConfirmLoad {
                fee_asset: TEMPO_USDT0.clone(),
                fee_assets: vec![GemFeeAsset::mock(TEMPO_USDT0.clone()), GemFeeAsset::mock(TEMPO_PATHUSD.clone())],
                ..GemConfirmLoad::mock()
            },
            transaction: Some(ConfirmTransaction {
                data: GemConfirmData {
                    fee_rates: vec![FeeRate::mock(FeePriority::Normal, 10), FeeRate::mock(FeePriority::Fast, 25)],
                    fee: TransactionFee {
                        fee: BigInt::from(1_000_000),
                        ..confirm_data.fee.clone()
                    },
                    ..confirm_data
                },
                ..ConfirmTransaction::mock()
            }),
        });
        let screen = network_fee_screen(&session, Currency::USD, GemNumberFormat { decimal_separator: ".".to_string() }).unwrap();
        let selected = |screen: &GemNetworkFeeScreen| screen.rates.iter().flat_map(|rates| &rates.rows).filter(|row| row.is_selected).map(|row| row.kind).collect::<Vec<_>>();

        assert_eq!(screen.with_change(GemNetworkFeeChange::default()), screen);

        let fast = screen.with_change(priority(FeePriority::Fast));
        assert_eq!(selected(&fast), vec![GemFeeRateKind::Priority { priority: FeePriority::Fast }]);
        assert_eq!(fast.fee, fast.rates.as_ref().and_then(|rates| rates.rows[1].amount.clone()), "the fee row follows the picked speed");
        assert_ne!(fast.fee, fast.with_change(priority(FeePriority::Normal)).fee);

        let pathusd = screen.with_change(GemNetworkFeeChange::fee_asset(&TEMPO_PATHUSD.id));
        assert_eq!(pathusd.fee_asset.as_ref().map(|fee_asset| &fee_asset.asset.id), Some(&TEMPO_PATHUSD.id));
        assert_eq!((pathusd.fee, pathusd.rates, pathusd.custom), (None, None, None), "amounts priced in the old fee token are not shown for the new one");
        assert_eq!(screen.with_change(GemNetworkFeeChange::fee_asset(&TEMPO_USDT0.id)), screen, "the fee token already shown changes nothing");
        assert_eq!(screen.with_change(GemNetworkFeeChange::fee_asset(&TEMPO_BRIDGED_USDC.id)), screen, "a token that is not offered cannot be picked");
    }

    #[test]
    fn test_a_picked_fee_asset_shows_at_once_and_its_fee_after_the_load() {
        let (paid, picked) = (Asset::mock_eth(), Asset::mock_ethereum_usdc());
        let state = |fee_asset: &Asset| ConfirmState {
            load: GemConfirmLoad {
                fee_asset: fee_asset.clone(),
                fee_assets: vec![GemFeeAsset::mock(paid.clone()), GemFeeAsset::mock(picked.clone())],
                ..GemConfirmLoad::mock()
            },
            transaction: Some(ConfirmTransaction {
                data: GemConfirmData {
                    fee_rates: vec![FeeRate::mock(FeePriority::Normal, 10)],
                    ..GemConfirmData::mock(Chain::Ethereum, TransactionInputType::Transfer { asset: paid.clone() })
                },
                ..ConfirmTransaction::mock()
            }),
        };
        let screen = |session: &ConfirmSession| network_fee_screen(session, Currency::USD, GemNumberFormat { decimal_separator: ".".to_string() }).unwrap();
        let shown = |session: &ConfirmSession| {
            let screen = screen(session);
            (screen.fee_asset.unwrap().asset, screen.fee.is_some(), screen.is_loading)
        };
        let ready = ConfirmSession::mock().loaded(state(&paid));
        let pending = ready.fee_paid_in(picked.id.clone());

        assert_eq!(shown(&ready), (paid.clone(), true, false));
        assert_eq!(shown(&ready.refreshed()), (paid.clone(), true, true), "a refresh keeps the fee it shows");
        assert_eq!(shown(&pending), (picked.clone(), false, true), "the fee of the previous asset is not the fee of the picked one");
        assert_eq!(pending.fee_asset(), picked);
        let drafted = screen(&ready).with_change(GemNetworkFeeChange::fee_asset(&picked.id));
        assert_eq!(screen(&pending), GemNetworkFeeScreen { is_loading: true, ..drafted }, "a saved pick shows what the sheet showed before it was saved");
        assert_eq!(shown(&pending.fee_paid_in(paid.id.clone())), (paid.clone(), true, true), "back to the asset the fee is known for");
        assert_eq!(shown(&pending.failed(GemConfirmError::Offline)), (picked.clone(), false, false));
        assert_eq!(shown(&pending.loaded(state(&picked))), (picked.clone(), true, false));
    }

    #[test]
    fn test_a_recipient_row_is_finished_before_it_leaves_core() {
        let transfer = GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Ethereum) });
        let contact = AddressName::mock("recipient", "John Smith", AddressType::Contact, VerificationStatus::Verified);
        let text = |text: &str| GemLocalizedText::Text { text: text.to_string() };
        let recipient_row = |transfer: &GemTransferData, address_name: Option<AddressName>| {
            rows(transfer, address_name).into_iter().find_map(|content| match content {
                GemConfirmRowContent::Recipient { row } => Some(row),
                _ => None,
            })
        };

        let named = recipient_row(&transfer, Some(contact)).unwrap();
        assert_eq!(named.text, text("John Smith"), "a contact with a picture needs no address beside its name");
        assert_eq!(
            named.avatar.as_ref().map(|avatar| avatar.initials.clone()),
            Some("JO".to_string()),
            "a contact reads as the initials Core writes everywhere else"
        );
        assert_eq!(named.short_address, Some("recipient".to_string()), "a name reveals the short address on a tap");
        assert_eq!(named.address, "recipient");
        assert!(named.is_selectable);

        let unnamed = recipient_row(&transfer, None).unwrap();
        assert_eq!(unnamed.avatar, None, "an address nobody named shows no avatar");
        assert_eq!(unnamed.short_address, None, "an unnamed address has nothing to reveal");
        assert_eq!(unnamed.text, text("recipient"), "an unnamed address reads as its short form");

        let own_wallet = recipient_row(&transfer, Some(AddressName::mock("recipient", "Savings", AddressType::InternalWallet, VerificationStatus::Verified))).unwrap();
        assert_eq!(own_wallet.text, text("Savings"), "the user's own wallet reads as its name alone");
        assert_eq!(own_wallet.short_address, Some("recipient".to_string()), "its address shows on a tap");

        let resolved = recipient_row(&transfer, Some(AddressName::mock("recipient", "vitalik.eth", AddressType::Address, VerificationStatus::Verified))).unwrap();
        assert_eq!(resolved.text, text("vitalik.eth (recipient)"), "a name the user did not give keeps the address beside it");

        let validator = DelegationValidator::stake(Chain::HyperCore, "0x000000000056f99d36b6f2e0c51fd41496bbacb8".into(), "ValiDAO".into(), true, 0.0, 0.0);
        let unstake = GemTransferData::mock(TransactionInputType::Stake {
            asset: Asset::from_chain(Chain::HyperCore),
            stake_type: StakeType::Unstake(Delegation::mock_with_validator(validator)),
        });
        assert_eq!(recipient_row(&unstake, None).map(|row| row.text), Some(text("ValiDAO")), "a validator reads as its name alone");

        let swap = GemTransferData::mock(TransactionInputType::Swap {
            from_asset: Asset::mock_eth(),
            to_asset: Asset::mock_ethereum_usdc(),
            swap_data: SwapData::mock_with_provider(SwapProvider::PancakeswapV3),
        });
        assert_eq!(recipient_row(&swap, None), None, "a swap names its provider in Swap Details, not on the confirmation screen");
    }

    #[test]
    fn the_confirm_rows_carry_their_finished_content() {
        let contents = rows(&GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Ethereum) }), None);
        assert!(matches!(
            &contents[0],
            GemConfirmRowContent::Row { row: GemListRow::Wallet { menu, .. } } if matches!(menu.as_slice(), [GemRowMenuItem::Copy { copy }, GemRowMenuItem::Open { url, .. }] if copy.value == "address" && url == "address")
        ));
        assert!(matches!(&contents[1], GemConfirmRowContent::Recipient { row } if row.chain == Chain::Ethereum && matches!(row.menu.as_slice(), [_, GemRowMenuItem::Open { url, .. }] if url == "recipient")));
        assert!(matches!(
            &contents[2],
            GemConfirmRowContent::Row { row: GemListRow::Network { chain: Chain::Ethereum, name, .. } } if name == "Ethereum"
        ));

        let token = rows(&GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::mock_ethereum_usdc() }), None);
        assert!(matches!(&token[2], GemConfirmRowContent::Row { row: GemListRow::Network { name, .. } } if name == "Ethereum (ERC20)"));

        let solana = GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Solana) });
        let without_memo = GemTransferData {
            recipient: GemRecipient { memo: None, ..solana.recipient.clone() },
            ..solana.clone()
        };
        let memo_row = |transfer: &GemTransferData| {
            rows(transfer, None).into_iter().find_map(|content| match content {
                GemConfirmRowContent::Row { row: row @ GemListRow::Memo { .. } } => Some(row),
                _ => None,
            })
        };
        assert_eq!(
            memo_row(&solana),
            Some(GemListRow::Memo {
                title: GemListRowTitle::Memo,
                value: "memo".to_string(),
                menu: vec![GemRowMenuItem::Copy { copy: GemCopy::plain("memo".to_string()) }],
            })
        );
        assert_eq!(
            memo_row(&without_memo),
            Some(GemListRow::Memo {
                title: GemListRowTitle::Memo,
                value: "-".to_string(),
                menu: vec![]
            }),
            "a placeholder memo has nothing to copy"
        );

        let dapp = rows(
            &GemTransferData::mock(TransactionInputType::Generic {
                asset: Asset::from_chain(Chain::Ethereum),
                metadata: ApplicationMetadata::mock(),
                extra: TransferDataExtra::mock(),
            }),
            None,
        );
        assert!(dapp.iter().any(|content| matches!(
            content,
            GemConfirmRowContent::Row { row: GemListRow::App { menu, .. } } if matches!(menu.as_slice(), [GemRowMenuItem::Open { url, .. }] if url == "https://example.com")
        )));
    }
}
