use std::fmt;

use crate::models::list::GemAddressRow;
use crate::services::chain::GemChainRow;
use crate::services::localization::GemLocalizedText;
use crate::services::onboarding::{GemSecurityReminderItem, GemSecurityReminderKind};
use primitives::{Chain, NameRecord, Wallet, WalletId, WalletListItem, WalletSource};

use super::rules;
use crate::models::state::GemListPhase;
use crate::services::nft::model::GemNftEntry;

#[derive(Clone, uniffi::Enum)]
pub enum GemWalletImportType {
    MulticoinPhrase { words: Vec<String>, chains: Vec<Chain> },
    SinglePhrase { words: Vec<String>, chain: Chain },
    PrivateKey { value: String, chain: Chain },
    Address { address: String, chain: Chain },
}

impl fmt::Debug for GemWalletImportType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MulticoinPhrase { words, chains } => f.debug_struct("MulticoinPhrase").field("word_count", &words.len()).field("chains", chains).finish(),
            Self::SinglePhrase { words, chain } => f.debug_struct("SinglePhrase").field("word_count", &words.len()).field("chain", chain).finish(),
            Self::PrivateKey { chain, .. } => f.debug_struct("PrivateKey").field("chain", chain).finish_non_exhaustive(),
            Self::Address { address, chain } => f.debug_struct("Address").field("address", address).field("chain", chain).finish(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemWalletImportKind {
    Phrase,
    PrivateKey,
    Address,
}

#[uniffi::export]
impl GemWalletImportKind {
    pub fn protects_input(&self) -> bool {
        !matches!(self, Self::Address)
    }

    pub fn supports_phrase_suggestions(&self) -> bool {
        matches!(self, Self::Phrase)
    }

    pub fn shows_view_only_warning(&self) -> bool {
        matches!(self, Self::Address)
    }

    pub fn resolves_names(&self) -> bool {
        matches!(self, Self::Address)
    }

    pub fn secret_kind(&self) -> Option<GemWalletSecretKind> {
        match self {
            Self::Phrase => Some(GemWalletSecretKind::Phrase),
            Self::PrivateKey => Some(GemWalletSecretKind::PrivateKey),
            Self::Address => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemWalletImportScreen {
    pub title: GemLocalizedText,
    pub kinds: Vec<GemWalletImportKind>,
    pub shows_kinds: bool,
}

#[derive(Clone, uniffi::Record)]
pub struct GemWalletImportRequest {
    pub kind: GemWalletImportKind,
    pub chain: Option<Chain>,
    pub input: String,
    pub name_record: Option<NameRecord>,
    pub default_name: String,
    pub source: WalletSource,
}

impl fmt::Debug for GemWalletImportRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GemWalletImportRequest")
            .field("kind", &self.kind)
            .field("chain", &self.chain)
            .field("default_name", &self.default_name)
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum GemWalletImportResult {
    New { wallet: Wallet },
    Existing { wallet: Wallet },
}

#[uniffi::export]
impl GemWalletImportResult {
    pub fn wallet(&self) -> Wallet {
        match self {
            Self::New { wallet, .. } | Self::Existing { wallet } => wallet.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemWalletDeletion {
    WalletsRemaining,
    LastWalletDeleted,
}

#[derive(Clone, PartialEq, uniffi::Enum)]
pub enum GemWalletSecret {
    Words { words: Vec<String> },
    PrivateKey { key: String, scope: GemPrivateKeyScope },
}

impl fmt::Debug for GemWalletSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Words { words } => f.debug_struct("Words").field("word_count", &words.len()).finish(),
            Self::PrivateKey { scope, .. } => f.debug_struct("PrivateKey").field("scope", scope).finish_non_exhaustive(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemSecretPhraseRow {
    Pair { left: usize, right: usize },
    Single { index: usize },
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemSecretPhrasePage {
    pub rows: Vec<GemSecretPhraseRow>,
    pub words_shown: usize,
}

#[uniffi::export]
pub fn secret_phrase_pages(word_count: usize) -> Vec<GemSecretPhrasePage> {
    rules::secret_phrase_pages(word_count)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemSecretWarning {
    DoNotShare,
    DoNotSharePrivateKey,
    SaveSafely,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemSecretScreen {
    pub title: GemLocalizedText,
    pub warning: GemSecretWarning,
}

#[uniffi::export]
pub fn secret_screen(kind: GemWalletSecretKind, is_new: bool) -> GemSecretScreen {
    rules::secret_screen(kind, is_new)
}

#[uniffi::export]
pub fn security_reminder_items(kind: GemSecurityReminderKind) -> Vec<GemSecurityReminderItem> {
    rules::security_reminder_items(kind)
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemWalletSubtitle {
    Multicoin,
    Address { value: String },
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum GemWalletPlaceholder {
    Multicoin,
    Chain { chain: Chain },
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemWalletRow {
    pub id: WalletId,
    pub name: String,
    pub subtitle: GemWalletSubtitle,
    pub placeholder: GemWalletPlaceholder,
    pub shows_watch_badge: bool,
    pub is_pinned: bool,
    pub is_current: bool,
    pub has_avatar: bool,
    pub image_url: Option<String>,
    pub delete_prompt: GemLocalizedText,
}

#[uniffi::export]
pub fn wallet_row(wallet: Wallet) -> GemWalletRow {
    rules::row(&WalletListItem::from(&wallet))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemWalletSectionKind {
    Pinned,
    Wallets,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemWalletSection {
    pub kind: GemWalletSectionKind,
    pub rows: Vec<GemWalletRow>,
}

#[uniffi::export]
pub fn wallet_sections(wallets: Vec<WalletListItem>, current_wallet_id: Option<WalletId>) -> Vec<GemWalletSection> {
    rules::sections(wallets, current_wallet_id.as_ref())
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemWalletDetails {
    pub row: GemWalletRow,
    pub backup: Option<GemSecretRow>,
    pub advanced: Option<GemSecretRow>,
    pub address: Option<GemAddressRow>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemSecretRow {
    pub title: GemLocalizedText,
    pub export: GemSecretExport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemSecretExport {
    Secret { kind: GemWalletSecretKind },
    PrivateKey { chain: Chain },
    PrivateKeyAccounts,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemPrivateKeyAccount {
    pub row: GemChainRow,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum GemPrivateKeyScope {
    OneChain,
    SharedChains { network_names: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GemWalletSecretKind {
    Phrase,
    PrivateKey,
}

#[cfg(test)]
mod secret_debug_tests {
    use super::*;

    #[test]
    fn test_debug_never_prints_an_import_or_exported_secret() {
        let words = vec!["abandon".to_string(), "ability".to_string()];
        let printed = format!(
            "{:?} {:?} {:?} {:?} {:?}",
            GemWalletImportType::MulticoinPhrase {
                words: words.clone(),
                chains: vec![Chain::Ethereum]
            },
            GemWalletImportType::SinglePhrase { words: words.clone(), chain: Chain::Bitcoin },
            GemWalletImportType::PrivateKey {
                value: "0xsecretkey".into(),
                chain: Chain::Ethereum
            },
            GemWalletSecret::Words { words },
            GemWalletSecret::PrivateKey {
                key: "0xsecretkey".into(),
                scope: GemPrivateKeyScope::OneChain,
            },
        );

        assert!(!printed.contains("abandon") && !printed.contains("ability") && !printed.contains("secretkey"), "{printed}");
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GemAvatarList {
    pub items: Vec<GemNftEntry>,
    pub phase: GemListPhase,
}
