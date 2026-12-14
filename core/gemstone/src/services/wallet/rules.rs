use std::collections::BTreeMap;

use gem_crypto::random;
use gem_derivation::default_derivation_path;
use gem_keystore::Mnemonic;
use primitives::{Account, AddressFormatStyle, AddressName, AddressType, BlockExplorerLink, Chain, ChainType, NameRecord, OptionStringExt, VerificationStatus, Wallet, WalletId, WalletListItem, WalletSource, WalletType};

use super::error::GemWalletImportError;
use super::model::{
    GemPrivateKeyAccount, GemPrivateKeyScope, GemSecretExport, GemSecretPhrasePage, GemSecretPhraseRow, GemSecretRow, GemSecretScreen, GemSecretWarning, GemWalletDetails, GemWalletImportKind, GemWalletImportScreen, GemWalletImportType,
    GemWalletPlaceholder, GemWalletRow, GemWalletSecretKind, GemWalletSection, GemWalletSectionKind, GemWalletSubtitle,
};
use crate::address_formatter::format_address;
use crate::models::list::{GemAddressRow, GemListRowTitle};
use crate::services::chain::chain_row;
use crate::services::localization::GemLocalizedText;
use crate::services::onboarding::{GemSecurityReminderItem, GemSecurityReminderKind};

const SECRET_PHRASE_COLUMNS: usize = 2;
pub const SECRET_PHRASE_WORDS: usize = 24;
const SECRET_PHRASE_PAGE_WORDS: usize = SECRET_PHRASE_WORDS / 2;
const PRIVATE_KEY_ACCOUNT_ADDRESS_STYLE: AddressFormatStyle = AddressFormatStyle::Short;
const EVM_NETWORKS_NAME: &str = "EVM";
use crate::address::parse_address;
use crate::keystore::GemKeystoreAccount;
use crate::signer::decode_private_key;

impl GemWalletImportType {
    pub fn validated(self) -> Result<Self, GemWalletImportError> {
        match self {
            Self::MulticoinPhrase { words, chains } => Ok(Self::MulticoinPhrase { words: validated_words(words)?, chains }),
            Self::SinglePhrase { words, chain } => Ok(Self::SinglePhrase { words: validated_words(words)?, chain }),
            Self::PrivateKey { value, chain } => {
                let value = value.trim().to_string();
                decode_private_key(chain, value.clone()).map_err(|_| GemWalletImportError::InvalidPrivateKey)?;
                Ok(Self::PrivateKey { value, chain })
            }
            Self::Address { address, chain } => {
                let address = parse_address(&address, chain).ok_or(GemWalletImportError::InvalidAddress)?;
                Ok(Self::Address { address, chain })
            }
        }
    }
}

const PHRASE_VERIFICATION_GROUP: usize = 4;
const PHRASE_VERIFICATION_CHOICES: usize = 6;

pub fn phrase_verification_places(word_count: usize) -> Vec<usize> {
    (0..word_count)
        .step_by(PHRASE_VERIFICATION_GROUP)
        .map(|start| start + random::index(PHRASE_VERIFICATION_GROUP.min(word_count - start)).unwrap_or_default())
        .collect()
}

pub fn phrase_verification_choices(place: usize, word_count: usize) -> Vec<usize> {
    let start = place.saturating_sub(PHRASE_VERIFICATION_CHOICES / 2).min(word_count.saturating_sub(PHRASE_VERIFICATION_CHOICES));
    let mut choices: Vec<usize> = (start..(start + PHRASE_VERIFICATION_CHOICES).min(word_count)).collect();
    random::shuffle(&mut choices).unwrap_or_default();
    choices
}

pub fn import_screen(chain: Option<Chain>) -> GemWalletImportScreen {
    GemWalletImportScreen {
        title: match chain {
            Some(chain) => GemLocalizedText::ChainNetworkName { chain },
            None => GemLocalizedText::WalletMulticoin,
        },
        shows_kinds: import_kinds(chain).len() > 1,
        kinds: import_kinds(chain),
    }
}

fn import_kinds(chain: Option<Chain>) -> Vec<GemWalletImportKind> {
    match chain {
        None => vec![GemWalletImportKind::Phrase],
        Some(chain) => [
            Some(GemWalletImportKind::Phrase),
            signer::supports_private_key_import(&chain).then_some(GemWalletImportKind::PrivateKey),
            Some(GemWalletImportKind::Address),
        ]
        .into_iter()
        .flatten()
        .collect(),
    }
}

pub fn import_request(kind: GemWalletImportKind, chain: Option<Chain>, input: &str, name_record: Option<&NameRecord>) -> Result<GemWalletImportType, GemWalletImportError> {
    let words = || input.split_whitespace().map(str::to_string).collect();
    match (kind, chain) {
        (GemWalletImportKind::Phrase, None) => Ok(GemWalletImportType::MulticoinPhrase { words: words(), chains: Chain::all() }),
        (GemWalletImportKind::Phrase, Some(chain)) => Ok(GemWalletImportType::SinglePhrase { words: words(), chain }),
        (GemWalletImportKind::PrivateKey, Some(chain)) => Ok(GemWalletImportType::PrivateKey { value: input.trim().to_string(), chain }),
        (GemWalletImportKind::Address, Some(chain)) => Ok(GemWalletImportType::Address {
            address: name_record.map(|record| record.address.trim()).non_empty().unwrap_or_else(|| input.trim()).to_string(),
            chain,
        }),
        (GemWalletImportKind::PrivateKey | GemWalletImportKind::Address, None) => Err(GemWalletImportError::MissingChain),
    }
}

pub fn import_name(name_record: Option<&NameRecord>, default_name: &str) -> String {
    name_record.map(|record| record.name.trim()).non_empty().unwrap_or_else(|| default_name.trim()).to_string()
}

fn validated_words(words: Vec<String>) -> Result<Vec<String>, GemWalletImportError> {
    let words: Vec<String> = words.iter().flat_map(|word| word.split_whitespace()).map(str::to_lowercase).collect();
    let phrase = words.join(" ");
    let invalid = Mnemonic::invalid_words(&phrase);
    if !invalid.is_empty() {
        return Err(GemWalletImportError::InvalidSecretPhraseWords { words: invalid });
    }
    if !Mnemonic::is_valid(&phrase) {
        return Err(GemWalletImportError::InvalidSecretPhrase);
    }
    Ok(words)
}

#[derive(Debug, Clone, PartialEq)]
pub enum SecretExport {
    Words,
    PrivateKey(Account),
    None,
}

pub fn secret_export(wallet: &Wallet) -> SecretExport {
    match wallet.wallet_type {
        WalletType::Multicoin | WalletType::Single => SecretExport::Words,
        WalletType::PrivateKey => wallet.accounts.first().cloned().map(SecretExport::PrivateKey).unwrap_or(SecretExport::None),
        WalletType::View => SecretExport::None,
    }
}

pub fn private_key_chains(wallet: &Wallet) -> Vec<Chain> {
    match wallet.wallet_type {
        WalletType::Multicoin | WalletType::Single => wallet.accounts.iter().map(|account| account.chain).filter(signer::supports_private_key_import).collect(),
        WalletType::PrivateKey => wallet.accounts.iter().map(|account| account.chain).collect(),
        WalletType::View => Vec::new(),
    }
}

pub fn private_key_accounts(wallet: &Wallet) -> Vec<GemPrivateKeyAccount> {
    let chains = private_key_chains(wallet);
    Chain::all()
        .into_iter()
        .filter(|chain| chains.contains(chain))
        .filter_map(|chain| wallet.account(chain))
        .map(|account| GemPrivateKeyAccount {
            row: chain_row(account.chain),
            address: format_address(&account.address, Some(account.chain), PRIVATE_KEY_ACCOUNT_ADDRESS_STYLE),
        })
        .collect()
}

pub fn private_key_scope(wallet: &Wallet, chain: Chain) -> GemPrivateKeyScope {
    let path = default_derivation_path(chain);
    let family: Vec<Chain> = Chain::all().into_iter().filter(|other| default_derivation_path(*other) == path).collect();
    let siblings: Vec<Chain> = family.iter().copied().filter(|other| *other != chain && wallet.account(*other).is_some()).collect();
    if siblings.is_empty() {
        return GemPrivateKeyScope::OneChain;
    }
    let network_names = match family.first().map(Chain::chain_type) {
        Some(ChainType::Ethereum) => EVM_NETWORKS_NAME.to_string(),
        _ => siblings.into_iter().map(|chain| chain_row(chain).title).collect::<Vec<_>>().join(", "),
    };
    GemPrivateKeyScope::SharedChains { network_names }
}

fn secret_row(export: GemSecretExport) -> GemSecretRow {
    let kind = match export {
        GemSecretExport::Secret { kind } => kind,
        GemSecretExport::PrivateKey { .. } | GemSecretExport::PrivateKeyAccounts => GemWalletSecretKind::PrivateKey,
    };
    GemSecretRow {
        title: GemLocalizedText::ShowSecret { kind },
        export,
    }
}

fn private_key_export(wallet: &Wallet) -> Option<GemSecretExport> {
    match private_key_chains(wallet).as_slice() {
        [] => None,
        [chain] => Some(GemSecretExport::PrivateKey { chain: *chain }),
        _ => Some(GemSecretExport::PrivateKeyAccounts),
    }
}

fn backup_export(wallet: &Wallet) -> Option<GemSecretExport> {
    let kind = match secret_export(wallet) {
        SecretExport::Words => GemWalletSecretKind::Phrase,
        SecretExport::PrivateKey(_) => GemWalletSecretKind::PrivateKey,
        SecretExport::None => return None,
    };
    Some(GemSecretExport::Secret { kind })
}

fn advanced_export(wallet: &Wallet) -> Option<GemSecretExport> {
    match wallet.wallet_type {
        WalletType::Multicoin | WalletType::Single => private_key_export(wallet),
        WalletType::PrivateKey | WalletType::View => None,
    }
}

pub fn secret_phrase_pages(word_count: usize) -> Vec<GemSecretPhrasePage> {
    let indexes: Vec<usize> = (0..word_count).collect();
    indexes
        .chunks(SECRET_PHRASE_PAGE_WORDS)
        .map(|page| GemSecretPhrasePage {
            rows: secret_phrase_rows(page),
            words_shown: page.last().map_or(0, |index| index + 1),
        })
        .collect()
}

pub fn secret_phrase_rows(indexes: &[usize]) -> Vec<GemSecretPhraseRow> {
    let per_column = indexes.len() / SECRET_PHRASE_COLUMNS;
    let pairs = (0..per_column).map(|row| GemSecretPhraseRow::Pair {
        left: indexes[row],
        right: indexes[row + per_column],
    });
    let odd_last = indexes.last().filter(|_| indexes.len() % SECRET_PHRASE_COLUMNS == 1).map(|index| GemSecretPhraseRow::Single { index: *index });
    pairs.chain(odd_last).collect()
}

pub fn secret_screen(kind: GemWalletSecretKind, is_new: bool) -> GemSecretScreen {
    GemSecretScreen {
        title: match is_new {
            true => GemLocalizedText::NewWallet,
            false => GemLocalizedText::SecretKind { kind },
        },
        warning: match (is_new, kind) {
            (true, _) => GemSecretWarning::SaveSafely,
            (false, GemWalletSecretKind::Phrase) => GemSecretWarning::DoNotShare,
            (false, GemWalletSecretKind::PrivateKey) => GemSecretWarning::DoNotSharePrivateKey,
        },
    }
}

pub fn security_reminder_items(kind: GemSecurityReminderKind) -> Vec<GemSecurityReminderItem> {
    vec![GemSecurityReminderItem::KeepSafe { kind }, GemSecurityReminderItem::DoNotShare { kind }, GemSecurityReminderItem::NoRecovery { kind }]
}

pub fn row(wallet: &WalletListItem) -> GemWalletRow {
    let common = |subtitle, placeholder, shows_watch_badge| GemWalletRow {
        id: wallet.id.clone(),
        name: wallet.name.clone(),
        subtitle,
        placeholder,
        shows_watch_badge,
        is_pinned: wallet.is_pinned,
        is_current: false,
        has_avatar: wallet.image_url.as_ref().is_some_and(|url| !url.is_empty()),
        image_url: wallet.image_url.clone(),
        delete_prompt: GemLocalizedText::DeleteConfirmation { name: wallet.name.clone() },
    };
    match &wallet.id {
        WalletId::Multicoin(_) => common(GemWalletSubtitle::Multicoin, GemWalletPlaceholder::Multicoin, false),
        WalletId::Single(chain, address) | WalletId::PrivateKey(chain, address) | WalletId::View(chain, address) => common(
            GemWalletSubtitle::Address {
                value: format_address(address, Some(*chain), AddressFormatStyle::Medium),
            },
            GemWalletPlaceholder::Chain { chain: *chain },
            matches!(wallet.id, WalletId::View(..)),
        ),
    }
}

pub fn sections(wallets: Vec<WalletListItem>, current_wallet_id: Option<&WalletId>) -> Vec<GemWalletSection> {
    let (pinned, rest): (Vec<GemWalletRow>, Vec<GemWalletRow>) = sorted_by_wallet_order(wallets, |wallet| wallet)
        .iter()
        .map(|wallet| GemWalletRow {
            is_current: current_wallet_id == Some(&wallet.id),
            ..row(wallet)
        })
        .partition(|row| row.is_pinned);
    [(GemWalletSectionKind::Pinned, pinned), (GemWalletSectionKind::Wallets, rest)]
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(kind, rows)| GemWalletSection { kind, rows })
        .collect()
}

pub fn details(wallet: &Wallet, address_url: impl Fn(Chain, String) -> BlockExplorerLink) -> GemWalletDetails {
    GemWalletDetails {
        row: row(&WalletListItem::from(wallet)),
        backup: backup_export(wallet).map(secret_row),
        advanced: advanced_export(wallet).map(secret_row),
        address: match wallet.accounts.as_slice() {
            [account] => Some(GemAddressRow::new(
                GemLocalizedText::RowTitle { title: GemListRowTitle::Address },
                account.chain,
                account.address.clone(),
                None,
                &address_url(account.chain, account.address.clone()),
                AddressFormatStyle::Short,
            )),
            _ => None,
        },
    }
}

pub fn is_new_wallet(source: &WalletSource, has_synced: bool) -> bool {
    match source {
        WalletSource::Create => !has_synced,
        WalletSource::Import => false,
    }
}

pub fn view_wallet(name: String, chain: Chain, address: String) -> Wallet {
    Wallet {
        id: WalletId::View(chain, address.clone()),
        external_id: None,
        name,
        index: 0,
        wallet_type: WalletType::View,
        accounts: vec![Account {
            chain,
            address,
            derivation_path: String::new(),
            extended_public_key: None,
        }],
        is_pinned: false,
        image_url: None,
        source: WalletSource::Import,
    }
}

pub fn account(account: GemKeystoreAccount) -> Account {
    Account {
        chain: account.chain,
        address: account.address,
        derivation_path: account.derivation_path,
        extended_public_key: account.public_key,
    }
}

pub fn next_wallet_index(wallets: &[Wallet]) -> i32 {
    wallets.iter().map(|wallet| wallet.index).max().map(|index| index + 1).unwrap_or(1)
}

fn missing_chains(wallet: &Wallet, chains: &[Chain]) -> Vec<Chain> {
    chains.iter().copied().filter(|chain| wallet.account(*chain).is_none()).collect()
}

pub fn wallets_missing_chains(wallets: Vec<Wallet>, chains: &[Chain]) -> Vec<(Wallet, Vec<Chain>)> {
    wallets
        .into_iter()
        .filter(|wallet| wallet.wallet_type == WalletType::Multicoin)
        .filter_map(|wallet| {
            let missing = missing_chains(&wallet, chains);
            (!missing.is_empty()).then_some((wallet, missing))
        })
        .collect()
}

pub fn sorted_by_wallet_order<T>(items: Vec<T>, wallet: impl Fn(&T) -> &WalletListItem) -> Vec<T> {
    let sorted: BTreeMap<((u8, i32), usize), T> = items
        .into_iter()
        .enumerate()
        .map(|(position, item)| {
            let order = wallet_order(&wallet(&item).id, wallet(&item).index);
            ((order, position), item)
        })
        .collect();
    sorted.into_values().collect()
}

fn wallet_order(wallet_id: &WalletId, index: i32) -> (u8, i32) {
    (wallet_id.wallet_type().rank(), index)
}

pub fn show_collections(wallet_type: WalletType, chains: &[Chain]) -> bool {
    match wallet_type {
        WalletType::Multicoin => true,
        WalletType::Single | WalletType::PrivateKey | WalletType::View => chains.first().is_some_and(Chain::is_nft_supported),
    }
}

pub fn wallet_address_names(wallet: &Wallet) -> Vec<AddressName> {
    wallet
        .accounts
        .iter()
        .map(|account| AddressName {
            chain: account.chain,
            address: account.address.clone(),
            name: wallet.name.clone(),
            address_type: AddressType::InternalWallet,
            status: VerificationStatus::Verified,
            image_url: None,
        })
        .collect()
}

pub fn hypercore_agent_addresses(wallet: &Wallet, wallets: &[Wallet]) -> Vec<String> {
    let is_hypercore = |account: &&Account| account.chain.chain_type() == ChainType::HyperCore;
    let held: Vec<&String> = wallets
        .iter()
        .filter(|other| other.id != wallet.id && other.wallet_type != WalletType::View)
        .flat_map(|other| other.accounts.iter().filter(is_hypercore))
        .map(|account| &account.address)
        .collect();
    wallet.accounts.iter().filter(is_hypercore).map(|account| &account.address).filter(|address| !held.contains(address)).cloned().collect()
}

pub fn next_current_wallet(wallets: &[Wallet]) -> Option<WalletId> {
    wallets.iter().min_by_key(|wallet| wallet_order(&wallet.id, wallet.index)).map(|wallet| wallet.id.clone())
}

pub fn legacy_keystore_id(wallet: &Wallet) -> String {
    wallet.external_id.clone().unwrap_or_else(|| wallet.id.id())
}

pub fn existing_wallet(wallets: &[Wallet], wallet_id: &WalletId, wallet_type: WalletType) -> Option<Wallet> {
    wallets.iter().find(|wallet| wallet.id == *wallet_id && wallet.wallet_type == wallet_type).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pinned_wallets_get_their_own_section_first() {
        let pinned = WalletListItem { is_pinned: true, ..WalletListItem::mock() };
        let plain = WalletListItem::mock_with_id(WalletId::Multicoin("plain".into()));

        let sections = sections(vec![plain.clone(), pinned.clone()], Some(&plain.id));
        assert_eq!(sections.iter().map(|section| section.kind).collect::<Vec<_>>(), vec![GemWalletSectionKind::Pinned, GemWalletSectionKind::Wallets]);
        assert_eq!(sections[0].rows, vec![row(&pinned)]);
        assert_eq!(sections[1].rows, vec![GemWalletRow { is_current: true, ..row(&plain) }], "the current wallet is marked where it is listed");

        assert_eq!(super::sections(vec![plain], None).len(), 1, "no empty pinned section");
    }

    #[test]
    fn test_only_a_created_wallet_that_never_synced_is_new() {
        assert!(is_new_wallet(&WalletSource::Create, false));
        assert!(!is_new_wallet(&WalletSource::Create, true));
        assert!(!is_new_wallet(&WalletSource::Import, false));
        assert!(!is_new_wallet(&WalletSource::Import, true));
    }

    #[test]
    fn test_the_import_screen_names_the_network_and_offers_one_kind_for_multicoin() {
        let multicoin = import_screen(None);
        let ethereum = import_screen(Some(Chain::Ethereum));

        assert_eq!(multicoin.title, GemLocalizedText::WalletMulticoin);
        assert_eq!(multicoin.kinds, vec![GemWalletImportKind::Phrase]);
        assert!(!multicoin.shows_kinds);
        assert_eq!(ethereum.title, GemLocalizedText::ChainNetworkName { chain: Chain::Ethereum });
        assert_eq!(ethereum.kinds, vec![GemWalletImportKind::Phrase, GemWalletImportKind::PrivateKey, GemWalletImportKind::Address]);
        assert!(ethereum.shows_kinds);
    }

    #[test]
    fn test_phrase_verification_offers_the_six_words_around_the_asked_place() {
        for place in 0..24 {
            let mut choices = phrase_verification_choices(place, 24);
            choices.sort();
            assert_eq!(choices.len(), 6);
            assert!(choices.contains(&place));
            assert_eq!(choices, (choices[0]..choices[0] + 6).collect::<Vec<usize>>(), "the words offered sit next to each other in the phrase");
        }
        let mut short = phrase_verification_choices(1, 4);
        short.sort();
        assert_eq!(short, vec![0, 1, 2, 3]);
        let seen: std::collections::HashSet<Vec<usize>> = (0..20).map(|_| phrase_verification_choices(10, 24)).collect();
        assert!(seen.len() > 1, "the offered words change order");
    }

    #[test]
    fn test_import_kinds_offer_a_private_key_only_where_the_chain_supports_it() {
        assert_eq!(import_kinds(None), vec![GemWalletImportKind::Phrase]);
        assert_eq!(import_kinds(Some(Chain::Ethereum)), vec![GemWalletImportKind::Phrase, GemWalletImportKind::PrivateKey, GemWalletImportKind::Address]);
        assert_eq!(import_kinds(Some(Chain::Bitcoin)), vec![GemWalletImportKind::Phrase, GemWalletImportKind::Address]);
        assert!(GemWalletImportKind::Phrase.protects_input() && GemWalletImportKind::PrivateKey.protects_input());
        assert!(!GemWalletImportKind::Address.protects_input());
        assert!(GemWalletImportKind::Phrase.supports_phrase_suggestions() && !GemWalletImportKind::Address.supports_phrase_suggestions());
        assert!(GemWalletImportKind::Address.shows_view_only_warning() && !GemWalletImportKind::Phrase.shows_view_only_warning());
        assert!(
            GemWalletImportKind::Address.resolves_names() && !GemWalletImportKind::Phrase.resolves_names() && !GemWalletImportKind::PrivateKey.resolves_names(),
            "only an address can be typed as a name"
        );
        assert_eq!(GemWalletImportKind::PrivateKey.secret_kind(), Some(GemWalletSecretKind::PrivateKey), "a key import warns about the key, not a Secret Phrase");
        assert_eq!(GemWalletImportKind::Address.secret_kind(), None, "an address is no secret");
    }

    #[test]
    fn test_import_request_splits_words_and_prefers_the_resolved_address() {
        let phrase = " alpha  bravo\tcharlie ";
        assert!(matches!(
            import_request(GemWalletImportKind::Phrase, None, phrase, None),
            Ok(GemWalletImportType::MulticoinPhrase { words, chains }) if words == ["alpha", "bravo", "charlie"] && chains == Chain::all()
        ));
        assert!(matches!(
            import_request(GemWalletImportKind::Phrase, Some(Chain::Solana), phrase, None),
            Ok(GemWalletImportType::SinglePhrase { words, chain: Chain::Solana }) if words.len() == 3
        ));
        assert!(matches!(
            import_request(GemWalletImportKind::PrivateKey, Some(Chain::Ethereum), " 0xabc ", None),
            Ok(GemWalletImportType::PrivateKey { value, chain: Chain::Ethereum }) if value == "0xabc"
        ));
        assert!(matches!(
            import_request(GemWalletImportKind::Address, Some(Chain::Ethereum), "vitalik.eth", Some(&NameRecord::mock("vitalik.eth", "0xd8dA"))),
            Ok(GemWalletImportType::Address { address, chain: Chain::Ethereum }) if address == "0xd8dA"
        ));
        assert!(matches!(
            import_request(GemWalletImportKind::Address, Some(Chain::Ethereum), " 0x123 ", Some(&NameRecord::mock("", ""))),
            Ok(GemWalletImportType::Address { address, .. }) if address == "0x123"
        ));
        assert_eq!(import_request(GemWalletImportKind::Address, None, "0x123", None).unwrap_err(), GemWalletImportError::MissingChain);
        assert_eq!(import_request(GemWalletImportKind::PrivateKey, None, "0x123", None).unwrap_err(), GemWalletImportError::MissingChain);
    }

    #[test]
    fn test_import_name_uses_the_resolved_name_unless_it_is_blank() {
        assert_eq!(import_name(Some(&NameRecord::mock("vitalik.eth", "0x1")), "Wallet #2"), "vitalik.eth");
        assert_eq!(import_name(Some(&NameRecord::mock("  ", "0x1")), "Wallet #2"), "Wallet #2");
        assert_eq!(import_name(None, "Wallet #2"), "Wallet #2");
        assert_eq!(import_name(None, "  "), "", "a blank default name is never stored as a wallet name");
    }

    const PHRASE: &str = "test test test test test test test test test test test junk";

    #[test]
    fn test_validate_import_phrase() {
        let words = |phrase: &str| phrase.split(' ').map(String::from).collect::<Vec<_>>();
        let validated = GemWalletImportType::SinglePhrase {
            words: vec![format!(" {PHRASE} ")],
            chain: Chain::Ethereum,
        }
        .validated()
        .unwrap();
        assert!(matches!(validated, GemWalletImportType::SinglePhrase { words: validated, .. } if validated == words(PHRASE)));

        assert_eq!(
            GemWalletImportType::MulticoinPhrase {
                words: words("test test test test test test test test test test test nope"),
                chains: vec![Chain::Ethereum],
            }
            .validated()
            .unwrap_err(),
            GemWalletImportError::InvalidSecretPhraseWords { words: vec!["nope".into()] }
        );
        assert_eq!(
            GemWalletImportType::MulticoinPhrase {
                words: words("test test test test test test test test test test test test"),
                chains: vec![Chain::Ethereum],
            }
            .validated()
            .unwrap_err(),
            GemWalletImportError::InvalidSecretPhrase
        );
    }

    #[test]
    fn test_validate_import_address_and_private_key() {
        let address = "0xd8da6bf26964af9d7eed9e03e53415d37aa96045";
        let validated = GemWalletImportType::Address {
            address: format!(" {address} "),
            chain: Chain::Ethereum,
        }
        .validated()
        .unwrap();
        assert!(matches!(validated, GemWalletImportType::Address { address, .. } if address == "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"));
        assert_eq!(
            GemWalletImportType::Address {
                address: "0x5615E8AB93b9d695b6d4d6545f7792aA59e1068a".into(),
                chain: Chain::Ethereum,
            }
            .validated()
            .unwrap_err(),
            GemWalletImportError::InvalidAddress
        );
        assert_eq!(
            GemWalletImportType::Address {
                address: "not an address".into(),
                chain: Chain::Ethereum,
            }
            .validated()
            .unwrap_err(),
            GemWalletImportError::InvalidAddress
        );
        assert_eq!(GemWalletImportType::PrivateKey { value: "zz".into(), chain: Chain::Ethereum }.validated().unwrap_err(), GemWalletImportError::InvalidPrivateKey);
        assert!(
            GemWalletImportType::PrivateKey {
                value: "0x4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318".into(),
                chain: Chain::Ethereum,
            }
            .validated()
            .is_ok()
        );
    }

    #[test]
    fn test_backup_and_advanced_rows_follow_the_wallet_type() {
        let link = |_: Chain, address: String| BlockExplorerLink::mock_with_address(&address);
        let row = |export| Some(secret_row(export));
        let multicoin = Wallet::mock_with_id(WalletId::Multicoin("0x1".to_string()), &[Chain::Ethereum, Chain::Bitcoin, Chain::Solana]);
        let single = Wallet::mock_with_id(WalletId::Single(Chain::Solana, "0x2".to_string()), &[Chain::Solana]);
        let single_bitcoin = Wallet::mock_with_id(WalletId::Single(Chain::Bitcoin, "0x3".to_string()), &[Chain::Bitcoin]);
        let private_key = Wallet::mock_with_id(WalletId::PrivateKey(Chain::Ethereum, "0x4".to_string()), &[Chain::Ethereum]);
        let view = Wallet::mock_with_id(WalletId::View(Chain::Ethereum, "0x5".to_string()), &[Chain::Ethereum]);

        let multicoin = details(&multicoin, link);
        assert_eq!(multicoin.backup, row(GemSecretExport::Secret { kind: GemWalletSecretKind::Phrase }));
        assert_eq!(multicoin.advanced, row(GemSecretExport::PrivateKeyAccounts));
        assert_eq!(multicoin.advanced.unwrap().title, GemLocalizedText::ShowSecret { kind: GemWalletSecretKind::PrivateKey });

        assert_eq!(details(&single, link).advanced, row(GemSecretExport::PrivateKey { chain: Chain::Solana }), "one account skips the picker");
        assert_eq!(details(&single_bitcoin, link).advanced, None, "no exportable key, no Advanced section");

        let private_key = details(&private_key, link);
        assert_eq!(
            private_key.backup,
            row(GemSecretExport::Secret { kind: GemWalletSecretKind::PrivateKey }),
            "a key wallet backs up through the private key reminder (#1394)"
        );
        assert_eq!(private_key.advanced, None);

        let view = details(&view, link);
        assert_eq!((view.backup, view.advanced), (None, None));
    }

    #[test]
    fn test_private_key_accounts_keep_importable_chains_in_chain_order() {
        let multicoin = Wallet::mock_with_id(WalletId::Multicoin("0x1".to_string()), &[Chain::Solana, Chain::Bitcoin, Chain::Ethereum, Chain::Cardano, Chain::Base]);
        let private_key = Wallet::mock_with_id(WalletId::PrivateKey(Chain::Ethereum, "0x2".to_string()), &[Chain::Ethereum]);
        let view = Wallet::mock_with_id(WalletId::View(Chain::Ethereum, "0x3".to_string()), &[Chain::Ethereum]);

        let accounts = private_key_accounts(&multicoin);
        assert_eq!(accounts.iter().map(|account| account.row.chain).collect::<Vec<_>>(), vec![Chain::Ethereum, Chain::Solana, Chain::Base]);
        assert_eq!(accounts[1].address, format_address(&multicoin.account(Chain::Solana).unwrap().address, Some(Chain::Solana), PRIVATE_KEY_ACCOUNT_ADDRESS_STYLE));
        assert_eq!(private_key_chains(&private_key), vec![Chain::Ethereum]);
        assert!(private_key_chains(&view).is_empty());
    }

    #[test]
    fn test_private_key_scope() {
        let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Injective, Chain::Cosmos, Chain::Osmosis, Chain::Celestia]);
        let evm = GemPrivateKeyScope::SharedChains { network_names: "EVM".to_string() };

        assert_eq!(private_key_scope(&wallet, Chain::Ethereum), evm);
        assert_eq!(private_key_scope(&wallet, Chain::Injective), evm);
        assert_eq!(
            private_key_scope(&wallet, Chain::Cosmos),
            GemPrivateKeyScope::SharedChains {
                network_names: "Osmosis, Celestia".to_string()
            }
        );
        assert_eq!(private_key_scope(&Wallet::mock(), Chain::Ethereum), GemPrivateKeyScope::OneChain);
    }

    #[test]
    fn test_secret_phrase_rows() {
        assert_eq!(secret_phrase_rows(&[0, 1, 2, 3]), vec![GemSecretPhraseRow::Pair { left: 0, right: 2 }, GemSecretPhraseRow::Pair { left: 1, right: 3 }]);
        assert_eq!(
            secret_phrase_rows(&[2, 6, 9, 13, 18]),
            vec![GemSecretPhraseRow::Pair { left: 2, right: 9 }, GemSecretPhraseRow::Pair { left: 6, right: 13 }, GemSecretPhraseRow::Single { index: 18 },]
        );
        assert_eq!(secret_phrase_rows(&[]), vec![]);
    }

    #[test]
    fn test_phrase_verification_asks_one_place_from_each_group() {
        for _ in 0..50 {
            let places = phrase_verification_places(24);
            assert_eq!(places.len(), 6);
            assert!(places.iter().enumerate().all(|(group, place)| place / PHRASE_VERIFICATION_GROUP == group));
        }
        assert_eq!(phrase_verification_places(5).last(), Some(&4));
        assert_eq!(phrase_verification_places(0), Vec::<usize>::new());
        let seen: std::collections::HashSet<Vec<usize>> = (0..20).map(|_| phrase_verification_places(24)).collect();
        assert!(seen.len() > 1);
    }

    #[test]
    fn test_the_secret_screen_frames_an_export_and_a_new_phrase_differently() {
        let export = secret_screen(GemWalletSecretKind::Phrase, false);
        assert_eq!(export.title, GemLocalizedText::SecretKind { kind: GemWalletSecretKind::Phrase });
        assert_eq!(export.warning, GemSecretWarning::DoNotShare);

        let new = secret_screen(GemWalletSecretKind::Phrase, true);
        assert_eq!(new.title, GemLocalizedText::NewWallet);
        assert_eq!(new.warning, GemSecretWarning::SaveSafely);

        let key = secret_screen(GemWalletSecretKind::PrivateKey, false);
        assert_eq!(key.warning, GemSecretWarning::DoNotSharePrivateKey, "a key screen never warns about a Secret Phrase (#1394)");
    }

    #[test]
    fn test_the_security_reminder_names_the_secret_it_protects() {
        for kind in [GemSecurityReminderKind::Phrase, GemSecurityReminderKind::PrivateKey, GemSecurityReminderKind::AccountKey] {
            assert_eq!(
                security_reminder_items(kind),
                vec![GemSecurityReminderItem::KeepSafe { kind }, GemSecurityReminderItem::DoNotShare { kind }, GemSecurityReminderItem::NoRecovery { kind }],
                "each reminder names the secret it protects; a key wallet never sees the Secret Phrase reminder (#1394)"
            );
        }
    }

    #[test]
    fn test_details_show_one_address_only_when_the_wallet_has_one_account() {
        let single = Wallet::mock_with_id(WalletId::Single(Chain::Ethereum, "0x2".to_string()), &[Chain::Ethereum]);
        let multicoin = Wallet::mock_with_id(WalletId::Multicoin("0x1".to_string()), &[Chain::Ethereum, Chain::Bitcoin]);

        let link = |_: Chain, address: String| BlockExplorerLink::mock_with_address(&address);
        let single_details = details(&single, link);
        assert_eq!(single_details.row.id, single.id);
        assert_eq!(single_details.address.map(|row| (row.chain, row.address)), Some((Chain::Ethereum, "address".to_string())));
        assert_eq!(details(&multicoin, link).address, None);
    }

    #[test]
    fn test_row_comes_from_the_wallet_id() {
        let multicoin = row(&WalletListItem::mock_with_id(WalletId::Multicoin("0x1".to_string())));
        assert_eq!(multicoin.subtitle, GemWalletSubtitle::Multicoin);
        assert_eq!(multicoin.placeholder, GemWalletPlaceholder::Multicoin);
        assert!(!multicoin.shows_watch_badge);

        let view = row(&WalletListItem::mock_with_id(WalletId::View(Chain::Ethereum, "0x2".to_string())));
        assert_eq!(
            view.subtitle,
            GemWalletSubtitle::Address {
                value: format_address("0x2", Some(Chain::Ethereum), AddressFormatStyle::Medium),
            }
        );
        assert_eq!(view.placeholder, GemWalletPlaceholder::Chain { chain: Chain::Ethereum });
        assert!(view.shows_watch_badge);

        let single = row(&WalletListItem::mock_with_id(WalletId::Single(Chain::Bitcoin, "bc1".to_string())));
        assert!(!single.shows_watch_badge);
        assert_eq!(single.delete_prompt, GemLocalizedText::DeleteConfirmation { name: single.name.clone() }, "deleting asks about the wallet by name");
    }

    #[test]
    fn test_wallets_missing_chains() {
        let multicoin = Wallet::mock_with_id(WalletId::Multicoin("0x1".to_string()), &[Chain::Ethereum]);
        let complete = Wallet::mock_with_id(WalletId::Multicoin("0x2".to_string()), &[Chain::Ethereum, Chain::Bitcoin]);
        let single = Wallet::mock_with_id(WalletId::Single(Chain::Ethereum, "0x3".to_string()), &[Chain::Ethereum]);

        let result = wallets_missing_chains(vec![multicoin.clone(), complete, single], &[Chain::Ethereum, Chain::Bitcoin]);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].0.id, multicoin.id);
        assert_eq!(result[0].1, vec![Chain::Bitcoin]);
    }

    #[test]
    fn test_existing_wallet_requires_same_type() {
        let id = WalletId::Single(Chain::Bitcoin, "bc1".to_string());
        let wallets = vec![Wallet::mock_with_id(id.clone(), &[Chain::Bitcoin])];

        assert!(existing_wallet(&wallets, &id, WalletType::Single).is_some());
        assert!(existing_wallet(&wallets, &id, WalletType::PrivateKey).is_none());
        assert!(existing_wallet(&wallets, &WalletId::Multicoin("0x".to_string()), WalletType::Multicoin).is_none());
    }

    #[test]
    fn test_next_current_wallet_prefers_multicoin_then_lowest_index() {
        let mut view = Wallet::mock_with_id(WalletId::View(Chain::Ethereum, "0xv".to_string()), &[Chain::Ethereum]);
        view.index = 0;
        let mut second = Wallet::mock_with_id(WalletId::Multicoin("0x2".to_string()), &[Chain::Ethereum]);
        second.index = 2;
        let mut first = Wallet::mock_with_id(WalletId::Multicoin("0x1".to_string()), &[Chain::Ethereum]);
        first.index = 1;

        assert_eq!(next_current_wallet(&[view, second, first.clone()]), Some(first.id));
        assert_eq!(next_current_wallet(&[]), None);
    }

    #[test]
    fn test_hypercore_agent_addresses_are_the_ones_no_other_signing_wallet_holds() {
        let chains = [Chain::Ethereum, Chain::HyperCore];
        let wallet = Wallet::mock_with_id(WalletId::Multicoin("0x1".to_string()), &chains);
        let key_wallet = Wallet::mock_with_id(WalletId::PrivateKey(Chain::HyperCore, "0x1".to_string()), &chains);
        let view = Wallet::mock_with_id(WalletId::View(Chain::HyperCore, "0x1".to_string()), &chains);
        let mut other = Wallet::mock_with_id(WalletId::Multicoin("0x2".to_string()), &chains);
        other.accounts = Account::mock_chains(&chains, "other");

        assert_eq!(hypercore_agent_addresses(&wallet, &[wallet.clone(), view, other]), vec!["address"]);
        assert_eq!(hypercore_agent_addresses(&wallet, &[wallet.clone(), key_wallet]), Vec::<String>::new());
        assert_eq!(hypercore_agent_addresses(&Wallet::mock_with_chains(&[Chain::Ethereum]), &[]), Vec::<String>::new());
    }

    #[test]
    fn test_show_collections_follows_the_first_account_chain_outside_multicoin() {
        assert!(show_collections(WalletType::Multicoin, &[Chain::Bitcoin]));
        assert!(show_collections(WalletType::Single, &[Chain::Ethereum]));
        assert!(!show_collections(WalletType::Single, &[Chain::Bitcoin]));
        assert!(!show_collections(WalletType::View, &[]));
    }

    #[test]
    fn test_view_wallet() {
        let result = view_wallet("Watch".to_string(), Chain::Ethereum, "0xabc".to_string());
        assert_eq!(result.id, WalletId::View(Chain::Ethereum, "0xabc".to_string()));
        assert_eq!(result.wallet_type, WalletType::View);
        assert_eq!(result.accounts.len(), 1);
        assert_eq!(result.accounts[0].address, "0xabc");
    }

    #[test]
    fn test_next_wallet_index_uses_highest_index() {
        assert_eq!(next_wallet_index(&[]), 1);
        let mut first = Wallet::mock_with_id(WalletId::Multicoin("1".into()), &[]);
        first.index = 3;
        let mut second = Wallet {
            wallet_type: WalletType::Single,
            ..Wallet::mock_with_id(WalletId::Multicoin("2".into()), &[])
        };
        second.index = 1;
        assert_eq!(next_wallet_index(&[first, second]), 4);
    }

    #[test]
    fn test_wallets_sort_by_type_then_index() {
        let watch = WalletListItem {
            index: 0,
            ..WalletListItem::mock_with_id(WalletId::View(Chain::Ethereum, "0xv".to_string()))
        };
        let second = WalletListItem {
            index: 2,
            ..WalletListItem::mock_with_id(WalletId::Multicoin("0x2".to_string()))
        };
        let first = WalletListItem {
            index: 1,
            ..WalletListItem::mock_with_id(WalletId::Multicoin("0x1".to_string()))
        };

        let sorted = sorted_by_wallet_order(vec![watch.clone(), second.clone(), first.clone()], |wallet| wallet);

        assert_eq!(sorted.iter().map(|wallet| wallet.id.clone()).collect::<Vec<_>>(), vec![first.id, second.id, watch.id]);
    }
}
