use super::with_utm_source;
use primitives::{Asset, Platform, StakeChain};

#[derive(uniffi::Enum, Clone, Debug, PartialEq)]
pub enum DocsUrl {
    Start,
    WhatIsWatchWallet,
    WhatIsSecretPhrase,
    WhatIsPrivateKey,
    HowToSecureSecretPhrase,
    TransactionStatus,
    NetworkFees,
    StakingLockTime,
    ExternallyControlledAccount,
    RootedDevice,
    PriceImpact,
    TokenApproval,
    Slippage,
    SwapProvider,
    FiatProvider,
    FiatProviderUnavailable,
    FeatureAvailability,
    StakingAPR,
    StakingStatus,
    StakingValidator,
    AccountMinimalBalance,
    TokenVerification,
    AddCustomToken,
    WalletConnect,
    HowStoreSecretPhrase,
    NoQuotes,
    CustomNodeRefused,
    Staking(StakeChain),
    PerpetualsFundingRate,
    PerpetualsLiquidationPrice,
    PerpetualsOpenInterest,
    PerpetualsFundingPayments,
    PerpetualsAutoclose,
    Dust,
    MigrateWallet,
}
const DOCS_URL: &str = "https://docs.gemwallet.com";

#[uniffi::export]
impl DocsUrl {
    pub fn url_for(&self, platform: Platform) -> String {
        with_utm_source(&self.url(), platform)
    }
}

impl DocsUrl {
    pub fn url(&self) -> String {
        let path = match self {
            Self::Start => "/",
            Self::WhatIsWatchWallet => "/faq/watch-wallet/",
            Self::WhatIsSecretPhrase => "/faq/secret-recovery-phrase/",
            Self::WhatIsPrivateKey => "/faq/private-key/",
            Self::HowToSecureSecretPhrase => "/faq/secure-recovery-phrase/",
            Self::TransactionStatus => "/faq/transaction-status/",
            Self::NetworkFees => "/faq/network-fees/",
            Self::StakingLockTime => "/faq/lock-time/",
            Self::ExternallyControlledAccount => "/guides/secure-wallet/externally-controlled-account/",
            Self::RootedDevice => "/guides/rooted-device/",
            Self::PriceImpact => "/faq/price-impact/",
            Self::TokenApproval => "/faq/token-approval/",
            Self::Slippage => "/faq/slippage/",
            Self::SwapProvider => "/faq/swap-provider/",
            Self::FiatProvider => "/faq/fiat-provider/",
            Self::FiatProviderUnavailable => "/troubleshoot/fiat-provider-unavailable/",
            Self::FeatureAvailability => "/faq/feature-availability/",
            Self::StakingAPR => "/faq/staking-apr/",
            Self::StakingStatus => "/faq/staking-status/",
            Self::StakingValidator => "/faq/staking-validator/",
            Self::AccountMinimalBalance => "/faq/account-minimal-balance/",
            Self::TokenVerification => "/faq/token-verification/",
            Self::AddCustomToken => "/guides/add-token/",
            Self::WalletConnect => "/guides/walletconnect/",
            Self::HowStoreSecretPhrase => "/faq/secure-recovery-phrase/#how-to-secure-my-secret-phrase/",
            Self::NoQuotes => "/troubleshoot/quote-error/",
            Self::CustomNodeRefused => "/troubleshoot/custom-node-refused/",
            Self::Staking(chain) => &format!("/defi/stake-{}/", Asset::from_chain(chain.chain()).symbol.to_lowercase()),
            Self::PerpetualsFundingRate => "/defi/perps/funding-apr/",
            Self::PerpetualsLiquidationPrice => "/defi/perps/liquidation-price/",
            Self::PerpetualsOpenInterest => "/defi/perps/open-interest/",
            Self::PerpetualsFundingPayments => "/defi/perps/funding-payment/",
            Self::PerpetualsAutoclose => "/defi/perps/auto-close/",
            Self::Dust => "/blockchains/bitcoin/dust/",
            Self::MigrateWallet => "/guides/migrate-wallet/",
        };
        format!("{DOCS_URL}{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_docs_url() {
        assert_eq!(DocsUrl::WhatIsSecretPhrase.url(), "https://docs.gemwallet.com/faq/secret-recovery-phrase/");
        assert_eq!(DocsUrl::WhatIsSecretPhrase.url_for(Platform::IOS), "https://docs.gemwallet.com/faq/secret-recovery-phrase/?utm_source=gemwallet_ios");
    }

    #[test]
    fn test_get_docs_url_staking() {
        use primitives::StakeChain;
        assert_eq!(DocsUrl::Staking(StakeChain::Solana).url(), "https://docs.gemwallet.com/defi/stake-sol/");
    }
}
