use primitives::name::{NameRecord, is_name};
use primitives::{AddressFormatStyle, Asset, Chain, ChainAsset, ContactData, WalletAddressItem, WalletType};

use super::model::{GemRecipientError, GemRecipientErrorDisplay, GemRecipientNext, GemRecipientRow, GemRecipientScan, GemRecipientType, GemRecipientValidation};
use crate::address::parse_address;
use crate::address_formatter::format_address;
use crate::models::custom_types::GemBigInt;
use crate::models::list::{GemGroup, GemListItem, GemListSectionTitle};
use crate::payment::{GemPaymentRecipient, GemPaymentStep, asset_step};
use crate::services::name::GemNameRecordState;
use crate::services::transfer::{GemRecipient, GemTransferData};
use crate::services::wallet::rules::sorted_by_wallet_order;
use payment::PaymentURLDecoder;
use primitives::{Payment, TransactionInputType};

pub fn validation(chain: Chain, input: &str, state: &GemNameRecordState) -> GemRecipientValidation {
    let address = address(chain, input, state);
    let is_valid = address.is_some();
    GemRecipientValidation {
        is_valid,
        address: address.unwrap_or_else(|| input.to_string()),
        error: error_display(chain, input, is_valid),
    }
}

pub fn recipient(chain: Chain, input: &str, state: &GemNameRecordState, memo: Option<String>, references: Vec<String>) -> Result<GemRecipient, GemRecipientError> {
    let name_record = state.record_ref();
    if name_record.is_some_and(|record| !matches_input(record, chain, input)) {
        return Err(GemRecipientError::NameRecordMismatch { chain });
    }
    let address = address(chain, input, state).ok_or(GemRecipientError::InvalidAddress { chain })?;
    Ok(GemRecipient {
        address,
        name: name_record.map(|record| record.name.clone()),
        memo: memo.map(|memo| memo.trim().to_string()).filter(|memo| !memo.is_empty()),
        references,
    })
}

fn matches_input(record: &NameRecord, chain: Chain, input: &str) -> bool {
    record.name == input && record.chain == chain
}

fn address(chain: Chain, input: &str, state: &GemNameRecordState) -> Option<String> {
    if !state.can_validate_recipient() {
        return None;
    }
    let address = match state.record_ref() {
        Some(record) if matches_input(record, chain, input) => &record.address,
        Some(_) => return None,
        None => input,
    };
    parse_address(address, chain)
}

fn error_display(chain: Chain, input: &str, is_valid: bool) -> Option<GemRecipientErrorDisplay> {
    let shows_error = !input.trim().is_empty() && !is_name(input) && !is_valid;
    shows_error.then(|| GemRecipientErrorDisplay::InvalidAddress {
        network: ChainAsset::from_chain(chain).network_name,
    })
}

pub fn scan_route(step: GemPaymentStep, recipient_type: &GemRecipientType) -> GemRecipientScan {
    match step {
        GemPaymentStep::Confirm { transfer } => match recipient_type {
            GemRecipientType::Asset { .. } => GemRecipientScan::Confirm { transfer },
            GemRecipientType::Nft { .. } => GemRecipientScan::Recipient {
                payment: GemPaymentRecipient { recipient: transfer.recipient, amount: None },
            },
        },
        GemPaymentStep::Amount { payment } | GemPaymentStep::Recipient { payment } => GemRecipientScan::Recipient { payment },
    }
}

pub fn next_step(recipient_type: GemRecipientType, payment: GemPaymentRecipient) -> GemRecipientNext {
    match recipient_type {
        GemRecipientType::Asset { asset } => match requested_transfer(&payment.recipient.address, &asset) {
            Some(transfer) => GemRecipientNext::Confirm { transfer },
            None => GemRecipientNext::Amount { payment },
        },
        GemRecipientType::Nft { nft_asset } => GemRecipientNext::Confirm {
            transfer: GemTransferData {
                input_type: TransactionInputType::TransferNft {
                    asset: Asset::from_chain(nft_asset.chain),
                    nft_asset,
                },
                recipient: payment.recipient,
                value: GemBigInt::from(0),
                use_max_amount: false,
            },
        },
    }
}

pub fn select_step(recipient_type: GemRecipientType, recipient: GemRecipient) -> Result<GemRecipientNext, GemRecipientError> {
    let validated = self::recipient(recipient_type.asset().chain(), &recipient.address, &GemNameRecordState::None, recipient.memo.clone(), vec![])?;
    Ok(next_step(
        recipient_type,
        GemPaymentRecipient {
            recipient: GemRecipient { name: recipient.name, ..validated },
            amount: None,
        },
    ))
}

fn requested_transfer(address: &str, asset: &Asset) -> Option<GemTransferData> {
    let Ok(Payment::Request { request }) = PaymentURLDecoder::decode(address) else {
        return None;
    };
    match asset_step(&request, asset)? {
        GemPaymentStep::Confirm { transfer } => Some(transfer),
        GemPaymentStep::Amount { .. } | GemPaymentStep::Recipient { .. } => None,
    }
}

fn contact_rows(contacts: Vec<ContactData>, chain: Chain) -> Vec<GemRecipientRow> {
    contacts
        .into_iter()
        .flat_map(|data| {
            let name = data.contact.name;
            data.addresses.into_iter().filter(move |address| address.chain == chain).map(move |address| {
                recipient_row(
                    chain,
                    address.id,
                    GemRecipient {
                        address: address.address,
                        name: Some(name.clone()),
                        memo: address.memo,
                        references: vec![],
                    },
                )
            })
        })
        .collect()
}

pub fn recipient_sections(wallets: Vec<WalletAddressItem>, chain: Chain, contacts: Vec<ContactData>) -> Vec<GemGroup> {
    let sorted = sorted_by_wallet_order(wallets, |item| &item.wallet);
    let rows = |include: &dyn Fn(&WalletAddressItem) -> bool| -> Vec<GemRecipientRow> {
        sorted
            .iter()
            .filter(|item| include(item))
            .map(|item| {
                recipient_row(
                    chain,
                    item.wallet.id.id(),
                    GemRecipient {
                        address: item.address.clone(),
                        name: Some(item.wallet.name.clone()),
                        memo: None,
                        references: vec![],
                    },
                )
            })
            .collect()
    };
    let is_view = |item: &WalletAddressItem| item.wallet.id.wallet_type() == WalletType::View;
    let section = |title: GemListSectionTitle, rows: Vec<GemRecipientRow>| (!rows.is_empty()).then(|| GemGroup::new(title, rows.into_iter().map(|row| GemListItem::Recipient { row }).collect()));

    [
        section(GemListSectionTitle::Pinned, rows(&|item| item.wallet.is_pinned)),
        section(GemListSectionTitle::Contacts, contact_rows(contacts, chain)),
        section(GemListSectionTitle::MyWallets, rows(&|item| !item.wallet.is_pinned && !is_view(item))),
        section(GemListSectionTitle::ViewWallets, rows(&|item| !item.wallet.is_pinned && is_view(item))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn recipient_row(chain: Chain, id: String, recipient: GemRecipient) -> GemRecipientRow {
    GemRecipientRow {
        id,
        title: recipient.name.clone().unwrap_or_default(),
        subtitle: format_address(&recipient.address, Some(chain), AddressFormatStyle::Medium),
        recipient,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::recipient::model::GemRecipientSession;
    use primitives::{Contact, ContactAddress, WalletId};

    use gem_spark::testkit::{INVOICE_2000_SATS, INVOICE_AMOUNTLESS};

    #[test]
    fn test_lightning_invoice_with_amount_goes_to_confirm() {
        let recipient_type = GemRecipientType::Asset { asset: Asset::from_chain(Chain::Lightning) };
        let invoice = format!("lightning:{}", INVOICE_2000_SATS);

        let GemRecipientNext::Confirm { transfer } = select_step(recipient_type.clone(), GemRecipient::address(invoice.clone())).unwrap() else {
            panic!()
        };
        assert_eq!(transfer.value, GemBigInt::from(2000u64));
        assert_eq!(transfer.recipient.address, INVOICE_2000_SATS);
    }

    #[test]
    fn test_lightning_amountless_invoice_asks_for_an_amount() {
        let recipient_type = GemRecipientType::Asset { asset: Asset::from_chain(Chain::Lightning) };

        assert!(matches!(select_step(recipient_type.clone(), GemRecipient::address(INVOICE_AMOUNTLESS.to_string())).unwrap(), GemRecipientNext::Amount { .. }));
        assert!(select_step(recipient_type, GemRecipient::address("spark1pgss9qfk8ygtphqqzkj2yhn43k3s7r3g8z822ffvpcm38ym094800574x5numh".to_string())).is_err());
    }

    const ADDRESS: &str = "0x1f9090aae28b8a3dceadf281b0f12828e676c326";
    const CHECKSUMMED: &str = "0x1f9090aaE28b8a3dCeaDf281B0F12828e676c326";

    #[test]
    fn test_a_pending_or_failed_name_lookup_is_never_a_valid_recipient() {
        let loading = GemNameRecordState::Loading {
            name: "h3rman.near".into(),
            chain: Chain::Near,
        };
        let pending = validation(Chain::Near, "h3rman.near", &loading);
        assert!(!pending.is_valid);
        assert!(pending.error.is_none());
        assert_eq!(pending.address, "h3rman.near");
        assert!(!validation(Chain::Near, "h3rman.near", &GemNameRecordState::Error).is_valid);
        assert!(validation(Chain::Near, "h3rman.near", &GemNameRecordState::None).is_valid);
        assert_eq!(recipient(Chain::Near, "h3rman.near", &loading, None, vec![]), Err(GemRecipientError::InvalidAddress { chain: Chain::Near }));
    }

    #[test]
    fn test_address_input_is_checksummed_and_validated() {
        let valid = validation(Chain::Ethereum, ADDRESS, &GemNameRecordState::None);
        assert!(valid.is_valid);
        assert_eq!(valid.address, CHECKSUMMED);
        assert!(valid.error.is_none());

        let invalid = validation(Chain::Ethereum, "0xinvalid", &GemNameRecordState::None);
        assert!(!invalid.is_valid);
        assert_eq!(
            invalid.error,
            Some(GemRecipientErrorDisplay::InvalidAddress {
                network: ChainAsset::from_chain(Chain::Ethereum).network_name
            })
        );
        assert!(validation(Chain::Ethereum, "", &GemNameRecordState::None).error.is_none());
        assert!(validation(Chain::Ethereum, "vitalik.eth", &GemNameRecordState::None).error.is_none());
        assert_eq!(
            validation(Chain::Tron, "yyy@gmail.com", &GemNameRecordState::None).error,
            Some(GemRecipientErrorDisplay::InvalidAddress {
                network: ChainAsset::from_chain(Chain::Tron).network_name
            }),
            "an email is an invalid address, not a name to look up"
        );

        let arbitrum = validation(Chain::Arbitrum, "0xinvalid", &GemNameRecordState::None);
        assert_eq!(
            arbitrum.error,
            Some(GemRecipientErrorDisplay::InvalidAddress { network: "Arbitrum".to_string() }),
            "the error names the network, not the chain's asset name"
        );
    }

    #[test]
    fn test_name_record_must_match_input_and_chain() {
        let ens = NameRecord::mock("vitalik.eth", ADDRESS);
        let valid = validation(Chain::Ethereum, "vitalik.eth", &GemNameRecordState::Complete { record: ens.clone() });
        assert!(valid.is_valid);
        assert_eq!(valid.address, CHECKSUMMED);

        assert!(!validation(Chain::Ethereum, "other.eth", &GemNameRecordState::Complete { record: ens.clone() }).is_valid);
        assert!(!validation(Chain::Polygon, "vitalik.eth", &GemNameRecordState::Complete { record: ens }).is_valid);
        assert!(
            !validation(
                Chain::Ethereum,
                "vitalik.eth",
                &GemNameRecordState::Complete {
                    record: NameRecord::mock("vitalik.eth", "0xbad")
                }
            )
            .is_valid
        );
    }

    #[test]
    fn test_recipient_builds_from_record_or_address() {
        let ens = NameRecord::mock("vitalik.eth", ADDRESS);
        let named = recipient(Chain::Ethereum, "vitalik.eth", &GemNameRecordState::Complete { record: ens.clone() }, Some("memo".into()), vec!["ref".into()]).unwrap();
        assert_eq!(named.address, CHECKSUMMED);
        assert_eq!(named.name.as_deref(), Some("vitalik.eth"));
        assert_eq!(named.memo.as_deref(), Some("memo"));
        assert_eq!(named.references, vec!["ref".to_string()]);

        let plain = recipient(Chain::Ethereum, ADDRESS, &GemNameRecordState::None, None, vec![]).unwrap();
        assert_eq!(plain.address, CHECKSUMMED);
        assert_eq!(plain.name, None);
        assert_eq!(
            recipient(Chain::Ethereum, "other.eth", &GemNameRecordState::Complete { record: ens }, None, vec![]),
            Err(GemRecipientError::NameRecordMismatch { chain: Chain::Ethereum })
        );
        assert_eq!(
            recipient(Chain::Ethereum, "0xinvalid", &GemNameRecordState::None, None, vec![]),
            Err(GemRecipientError::InvalidAddress { chain: Chain::Ethereum })
        );
    }

    #[test]
    fn test_input_is_trimmed_and_prefix_is_case_sensitive() {
        let padded = format!("  {ADDRESS} \n");
        assert!(validation(Chain::Ethereum, &padded, &GemNameRecordState::None).is_valid);
        assert_eq!(recipient(Chain::Ethereum, &padded, &GemNameRecordState::None, None, vec![]).unwrap().address, CHECKSUMMED);

        let upper_prefix = ADDRESS.replacen("0x", "0X", 1);
        assert!(!validation(Chain::Ethereum, &upper_prefix, &GemNameRecordState::None).is_valid);
        assert_eq!(
            recipient(Chain::Ethereum, &upper_prefix, &GemNameRecordState::None, None, vec![]),
            Err(GemRecipientError::InvalidAddress { chain: Chain::Ethereum })
        );
    }

    #[test]
    fn test_invalid_checksum_stays_as_entered() {
        let input = "0x5615E8AB93b9d695b6d4d6545f7792aA59e1068a";
        for chain in [Chain::Ethereum, Chain::Arbitrum, Chain::HyperCore] {
            assert_eq!(
                validation(chain, input, &GemNameRecordState::None),
                GemRecipientValidation {
                    is_valid: false,
                    address: input.to_string(),
                    error: Some(GemRecipientErrorDisplay::InvalidAddress {
                        network: ChainAsset::from_chain(chain).network_name,
                    }),
                }
            );
            assert_eq!(recipient(chain, input, &GemNameRecordState::None, None, vec![]), Err(GemRecipientError::InvalidAddress { chain }));
        }
    }

    #[test]
    fn test_name_record_matching_is_exact() {
        let ens = NameRecord::mock("vitalik.eth", ADDRESS);
        assert!(!validation(Chain::Ethereum, "Vitalik.eth", &GemNameRecordState::Complete { record: ens.clone() }).is_valid);
        assert_eq!(
            recipient(Chain::Ethereum, "Vitalik.eth", &GemNameRecordState::Complete { record: ens.clone() }, None, vec![]),
            Err(GemRecipientError::NameRecordMismatch { chain: Chain::Ethereum })
        );
        assert_eq!(
            recipient(Chain::Ethereum, " vitalik.eth", &GemNameRecordState::Complete { record: ens.clone() }, None, vec![]),
            Err(GemRecipientError::NameRecordMismatch { chain: Chain::Ethereum })
        );
        assert_eq!(
            recipient(Chain::Polygon, "vitalik.eth", &GemNameRecordState::Complete { record: ens }, None, vec![]),
            Err(GemRecipientError::NameRecordMismatch { chain: Chain::Polygon })
        );

        let empty = NameRecord::mock("vitalik.eth", "");
        assert_eq!(
            recipient(Chain::Ethereum, "vitalik.eth", &GemNameRecordState::Complete { record: empty.clone() }, None, vec![]),
            Err(GemRecipientError::InvalidAddress { chain: Chain::Ethereum })
        );
        let fallback = validation(Chain::Ethereum, "vitalik.eth", &GemNameRecordState::Complete { record: empty });
        assert!(!fallback.is_valid);
        assert_eq!(fallback.address, "vitalik.eth");
    }

    #[test]
    fn test_non_evm_addresses_keep_their_case() {
        let near = recipient(Chain::Near, "h3rman.near", &GemNameRecordState::None, None, vec![]).unwrap();
        assert_eq!(near.address, "h3rman.near");
        assert_eq!(near.name, None);

        let solana = "GvhwZwtV32kYUXUw965CUM3KGPdtBsDwPVpi92brY5R2";
        assert_eq!(validation(Chain::Solana, solana, &GemNameRecordState::None).address, solana);
        assert!(validation(Chain::Solana, solana, &GemNameRecordState::None).is_valid);

        let tron = "TJRyWwFs9wTFGZg3JbrVriFbNfCug5tDeC";
        let tron_recipient = recipient(Chain::Tron, tron, &GemNameRecordState::None, Some("  memo ".into()), vec!["a".into(), "b".into()]).unwrap();
        assert_eq!(tron_recipient.address, tron);
        assert_eq!(tron_recipient.memo.as_deref(), Some("memo"));
        assert_eq!(tron_recipient.references, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(
            recipient(Chain::Tron, &tron.to_lowercase(), &GemNameRecordState::None, None, vec![]),
            Err(GemRecipientError::InvalidAddress { chain: Chain::Tron })
        );
    }

    #[test]
    fn test_scan_confirms_an_asset_payment_and_otherwise_fills_the_recipient() {
        let asset = GemRecipientType::Asset { asset: Asset::from_chain(Chain::Ethereum) };
        let nft = GemRecipientType::Nft { nft_asset: primitives::NFTAsset::mock() };
        let confirm = || GemPaymentStep::Confirm {
            transfer: GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Ethereum) }),
        };
        let payment = GemPaymentRecipient {
            recipient: GemRecipient::address(ADDRESS.to_string()),
            amount: Some("1.5".to_string()),
        };

        let GemRecipientScan::Confirm { transfer } = scan_route(confirm(), &asset) else { panic!("an asset payment confirms") };
        assert_eq!(transfer.recipient.address, "recipient");

        let GemRecipientScan::Recipient { payment: filled } = scan_route(confirm(), &nft) else {
            panic!("an NFT only takes the recipient")
        };
        assert_eq!(filled.recipient.address, "recipient");
        assert_eq!(filled.amount, None);

        for step in [GemPaymentStep::Amount { payment: payment.clone() }, GemPaymentStep::Recipient { payment: payment.clone() }] {
            let GemRecipientScan::Recipient { payment: filled } = scan_route(step, &asset) else {
                panic!("a partial payment fills the recipient")
            };
            assert_eq!(filled, payment);
        }
    }

    #[test]
    fn test_next_goes_to_the_amount_for_an_asset_and_to_confirm_for_an_nft() {
        let payment = GemPaymentRecipient {
            recipient: GemRecipient::address(ADDRESS.to_string()),
            amount: Some("2".to_string()),
        };
        let nft_asset = primitives::NFTAsset::mock();

        assert!(matches!(
            next_step(GemRecipientType::Asset { asset: Asset::from_chain(Chain::Ethereum) }, payment.clone()),
            GemRecipientNext::Amount { payment: found } if found == payment
        ));
        match next_step(GemRecipientType::Nft { nft_asset: nft_asset.clone() }, payment) {
            GemRecipientNext::Confirm { transfer } => {
                assert!(matches!(transfer.input_type, TransactionInputType::TransferNft { asset, nft_asset: found } if asset == Asset::from_chain(nft_asset.chain) && found.id == nft_asset.id));
                assert_eq!(transfer.recipient.address, ADDRESS);
                assert_eq!(transfer.value, GemBigInt::from(0));
                assert!(!transfer.use_max_amount);
            }
            GemRecipientNext::Amount { .. } => panic!("an nft recipient goes straight to confirm"),
        }
    }

    fn recipient_rows(section: &GemGroup) -> Vec<GemRecipientRow> {
        section
            .items
            .iter()
            .filter_map(|item| match item {
                GemListItem::Recipient { row } => Some(row.clone()),
                _ => None,
            })
            .collect()
    }

    fn names(section: &GemGroup) -> Vec<String> {
        recipient_rows(section).into_iter().map(|row| row.title).collect()
    }

    fn ids(section: &GemGroup) -> Vec<String> {
        recipient_rows(section).into_iter().map(|row| row.id).collect()
    }

    fn title(title: GemListSectionTitle) -> Option<crate::services::localization::GemLocalizedText> {
        Some(crate::services::localization::GemLocalizedText::SectionTitle { title })
    }

    #[test]
    fn test_the_recipient_session_keeps_a_scanned_payment_until_the_address_changes() {
        let asset = GemRecipientType::Asset { asset: Asset::from_chain(Chain::Ethereum) };
        let payment = GemPaymentRecipient {
            recipient: GemRecipient {
                address: ADDRESS.to_string(),
                name: None,
                memo: Some("42".to_string()),
                references: vec!["ref".to_string()],
            },
            amount: Some("1.5".to_string()),
        };
        let scanned = GemRecipientSession::default().on_memo_changed("typed".to_string()).on_payment(payment.clone());
        assert_eq!(scanned.address, ADDRESS);
        assert_eq!(scanned.memo, "42", "a scanned memo replaces the typed one");
        assert_eq!(scanned.on_address_changed(ADDRESS.to_string()).payment, Some(payment));
        assert_eq!(scanned.on_address_changed("0x1".to_string()).payment, None, "editing the address drops the scanned amount");

        match scanned.next(asset.clone(), GemNameRecordState::None).unwrap() {
            GemRecipientNext::Amount { payment } => {
                assert_eq!(payment.amount.as_deref(), Some("1.5"));
                assert_eq!(payment.recipient.memo.as_deref(), Some("42"));
                assert_eq!(payment.recipient.references, vec!["ref".to_string()]);
            }
            GemRecipientNext::Confirm { .. } => panic!("an asset recipient asks for an amount"),
        }
        assert!(scanned.on_address_changed("not an address".to_string()).next(asset, GemNameRecordState::None).is_err());
    }

    #[test]
    fn test_a_scanned_memo_never_rides_to_the_next_scanned_address() {
        let payment = |address: &str, memo: Option<&str>| GemPaymentRecipient {
            recipient: GemRecipient {
                address: address.to_string(),
                name: None,
                memo: memo.map(str::to_string),
                references: vec![],
            },
            amount: None,
        };
        let first = GemRecipientSession::default().on_payment(payment(ADDRESS, Some("42")));

        assert_eq!(first.on_payment(payment(CHECKSUMMED, None)).memo, "", "the first QR's memo is dropped");
        assert_eq!(first.on_address_changed(String::new()).memo, "", "clearing the scanned address drops its memo");
        assert_eq!(first.on_address_changed(String::new()).on_payment(payment(CHECKSUMMED, None)).memo, "");
        assert_eq!(first.on_address_changed(ADDRESS.to_string()).memo, "42");
        assert_eq!(first.on_payment(payment(CHECKSUMMED, Some("7"))).memo, "7");
        assert_eq!(first.on_memo_changed("typed".to_string()).on_payment(payment(CHECKSUMMED, None)).memo, "typed");
        assert_eq!(
            GemRecipientSession::default().on_memo_changed("typed".to_string()).on_payment(payment(ADDRESS, None)).memo,
            "typed",
            "a typed memo survives scanning an address-only QR"
        );
    }

    #[test]
    fn test_selecting_a_saved_recipient_keeps_its_name_and_memo_without_an_amount() {
        let asset = GemRecipientType::Asset { asset: Asset::from_chain(Chain::Ethereum) };
        let contact = GemRecipient {
            address: ADDRESS.to_string(),
            name: Some("Alice".to_string()),
            memo: Some("7".to_string()),
            references: vec![],
        };

        match select_step(asset.clone(), contact).unwrap() {
            GemRecipientNext::Amount { payment } => {
                assert_eq!(payment.recipient.name.as_deref(), Some("Alice"));
                assert_eq!(payment.recipient.memo.as_deref(), Some("7"));
                assert_eq!(payment.amount, None);
            }
            GemRecipientNext::Confirm { .. } => panic!("an asset recipient asks for an amount"),
        }
        assert!(
            select_step(
                asset,
                GemRecipient {
                    address: "0x1".to_string(),
                    name: None,
                    memo: None,
                    references: vec![]
                }
            )
            .is_err()
        );
    }

    #[test]
    fn test_a_private_key_wallet_is_offered_beside_the_other_wallets() {
        let wallets = vec![
            WalletAddressItem::mock("watching", WalletId::View(Chain::Ethereum, "0x5".to_string()), false),
            WalletAddressItem::mock("private key", WalletId::PrivateKey(Chain::Ethereum, "0x3".to_string()), false),
            WalletAddressItem::mock("single", WalletId::Single(Chain::Ethereum, "0x4".to_string()), false),
            WalletAddressItem::mock("multicoin", WalletId::Multicoin("0x2".to_string()), false),
            WalletAddressItem::mock("pinned", WalletId::Multicoin("0x1".to_string()), true),
        ];

        let alice = ContactData {
            contact: Contact::mock(),
            addresses: vec![ContactAddress {
                address: "0x71C7656EC7ab88b098defB751B7401B5f6d8976F".to_string(),
                memo: Some("1".to_string()),
                ..ContactAddress::mock("a")
            }],
        };

        let sections = recipient_sections(wallets, Chain::Ethereum, vec![alice]);

        assert_eq!(names(&sections[0]), vec!["pinned"]);
        assert_eq!(sections[1].title, title(GemListSectionTitle::Contacts));
        assert_eq!(
            recipient_rows(&sections[1]),
            vec![GemRecipientRow {
                id: "a".to_string(),
                title: "Alice".to_string(),
                subtitle: format_address("0x71C7656EC7ab88b098defB751B7401B5f6d8976F", Some(Chain::Ethereum), AddressFormatStyle::Medium),
                recipient: GemRecipient {
                    memo: Some("1".to_string()),
                    ..GemRecipient::named("0x71C7656EC7ab88b098defB751B7401B5f6d8976F".to_string(), "Alice".to_string())
                },
            }]
        );
        assert_eq!(names(&sections[2]), vec!["multicoin", "single", "private key"], "wallets keep the order of the wallets list");
        assert_eq!(names(&sections[3]), vec!["watching"]);
    }

    #[test]
    fn test_each_contact_address_on_the_chain_is_a_recipient_named_after_its_contact() {
        let contacts = vec![
            ContactData {
                contact: Contact::mock(),
                addresses: vec![
                    ContactAddress {
                        memo: Some("1".to_string()),
                        ..ContactAddress::mock("a")
                    },
                    ContactAddress {
                        chain: Chain::Bitcoin,
                        ..ContactAddress::mock("b")
                    },
                ],
            },
            ContactData {
                contact: Contact { name: "Bob".to_string(), ..Contact::mock() },
                addresses: vec![],
            },
        ];

        assert_eq!(
            contact_rows(contacts, Chain::Ethereum),
            vec![GemRecipientRow {
                id: "a".to_string(),
                title: "Alice".to_string(),
                subtitle: format_address("0xa", Some(Chain::Ethereum), AddressFormatStyle::Medium),
                recipient: GemRecipient {
                    memo: Some("1".to_string()),
                    ..GemRecipient::named("0xa".to_string(), "Alice".to_string())
                },
            }]
        );
    }

    #[test]
    fn test_identical_recipients_keep_the_id_of_their_wallet_or_contact_address() {
        let multicoin = WalletId::Multicoin("0x1".to_string());
        let private_key = WalletId::PrivateKey(Chain::Ethereum, "0x1".to_string());
        let wallets = vec![WalletAddressItem::mock("Main", multicoin.clone(), false), WalletAddressItem::mock("Main", private_key.clone(), false)];
        let contacts = vec![
            ContactData {
                contact: Contact::mock(),
                addresses: vec![ContactAddress::mock("a")],
            },
            ContactData {
                contact: Contact { id: "copy".to_string(), ..Contact::mock() },
                addresses: vec![ContactAddress {
                    id: "b".to_string(),
                    ..ContactAddress::mock("a")
                }],
            },
        ];

        let sections = recipient_sections(wallets, Chain::Ethereum, contacts);
        let contact_entries = recipient_rows(&sections[0]);
        let wallet_entries = recipient_rows(&sections[1]);

        assert_eq!(contact_entries[0].recipient, contact_entries[1].recipient);
        assert_eq!(wallet_entries[0].recipient, wallet_entries[1].recipient);
        assert_eq!(ids(&sections[0]), vec!["a", "b"]);
        assert_eq!(ids(&sections[1]), vec![multicoin.id(), private_key.id()]);
    }

    #[test]
    fn test_an_empty_section_is_left_out_and_contacts_only_appear_when_there_are_some() {
        let sections = recipient_sections(vec![WalletAddressItem::mock("watching", WalletId::View(Chain::Ethereum, "0x5".to_string()), false)], Chain::Ethereum, vec![]);

        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].title, title(GemListSectionTitle::ViewWallets));
    }

    #[test]
    fn test_a_pinned_view_wallet_stays_in_the_pinned_section() {
        let sections = recipient_sections(vec![WalletAddressItem::mock("watching", WalletId::View(Chain::Ethereum, "0x5".to_string()), true)], Chain::Ethereum, vec![]);

        assert_eq!(names(&sections[0]), vec!["watching"]);
        assert_eq!(sections.len(), 1);
    }
}
