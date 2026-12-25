use std::error::Error;
use std::fmt;

use crate::Localize;
use config_keys::RateLimitKey;
use localizer::LanguageLocalizer;
use strum::Display;

#[derive(Debug)]
pub enum RewardsError {
    Username(String),
    Referral(String),
    Redemption(String),
}

impl fmt::Display for RewardsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RewardsError::Username(msg) => write!(f, "{}", msg),
            RewardsError::Referral(msg) => write!(f, "{}", msg),
            RewardsError::Redemption(msg) => write!(f, "{}", msg),
        }
    }
}

impl Error for RewardsError {}

#[derive(Debug, Clone, PartialEq)]
pub enum UsernameValidationError {
    TooShort(usize),
    TooLong(usize),
    InvalidCharacters,
    AlreadyTaken,
    WalletHasUsername,
}

impl fmt::Display for UsernameValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort(min_length) => write!(f, "Username must be at least {} characters", min_length),
            Self::TooLong(max_length) => write!(f, "Username must be at most {} characters", max_length),
            Self::InvalidCharacters => write!(f, "Username must contain only letters and digits"),
            Self::AlreadyTaken => write!(f, "Username already taken"),
            Self::WalletHasUsername => write!(f, "Wallet already has a username"),
        }
    }
}

impl Error for UsernameValidationError {}

#[derive(Debug, Clone, PartialEq, Display)]
#[strum(serialize_all = "camelCase")]
pub enum ReferralError {
    InvalidCode,
    CodeDoesNotExist,
    RewardsNotEnabled,
    ReferrerLimitReached,
    CannotReferSelf,
    AlreadyVerified,
    DeviceAlreadyUsed,
    EligibilityExpired(i64),
    #[strum(transparent)]
    LimitReached(RateLimitKey),
    CountryIneligible(String),
    CodeMismatch,
    DeviceMismatch,
    DeviceDisabled,
    InvalidDeviceToken,
    TorNotAllowed,
    DuplicateAttempt,
    RiskScoreExceeded,
    #[strum(transparent)]
    Internal(String),
}

impl Error for ReferralError {}

impl Localize for ReferralError {
    fn localize(&self, locale: &str) -> String {
        let localizer = LanguageLocalizer::new_with_language(locale);
        match self {
            Self::InvalidCode | Self::CodeDoesNotExist => localizer.rewards_error_referral_code_not_exist(),
            Self::RewardsNotEnabled => localizer.rewards_error_referral_rewards_not_enabled(),
            Self::ReferrerLimitReached => localizer.rewards_error_referral_referrer_limit_reached(),
            Self::CannotReferSelf => localizer.rewards_error_referral_cannot_refer_self(),
            Self::AlreadyVerified | Self::DeviceAlreadyUsed => localizer.rewards_error_referral_device_already_used(),
            Self::EligibilityExpired(days) => localizer.rewards_error_referral_eligibility_expired(*days),
            Self::LimitReached(_) => localizer.rewards_error_referral_limit_reached(),
            Self::CountryIneligible(country) => localizer.rewards_error_referral_country_ineligible(country),
            Self::CodeMismatch | Self::DeviceMismatch | Self::DeviceDisabled | Self::InvalidDeviceToken | Self::TorNotAllowed | Self::DuplicateAttempt | Self::RiskScoreExceeded => localizer.rewards_error_referral_not_eligible(),
            Self::Internal(_) => localizer.errors_generic(),
        }
    }
}

impl ReferralError {
    pub fn internal(error: impl fmt::Display) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<Box<dyn Error + Send + Sync>> for ReferralError {
    fn from(error: Box<dyn Error + Send + Sync>) -> Self {
        Self::internal(error)
    }
}

#[derive(Debug, PartialEq, Display)]
pub enum RewardsRedemptionError {
    #[strum(to_string = "Not eligible for rewards")]
    NotEligible,
    #[strum(to_string = "Redemption limit reached")]
    LimitReached,
    #[strum(to_string = "Account too new for redemption")]
    AccountTooNew,
    #[strum(to_string = "Must wait after recent referral activity")]
    CooldownNotElapsed,
    #[strum(to_string = "Not enough points")]
    NotEnoughPoints,
    #[strum(to_string = "Redemption option is no longer available")]
    OptionNotAvailable,
    #[strum(to_string = "No username found for address")]
    NoUsername,
}

impl Error for RewardsRedemptionError {}

impl Localize for RewardsRedemptionError {
    fn localize(&self, locale: &str) -> String {
        let localizer = LanguageLocalizer::new_with_language(locale);
        match self {
            Self::NotEligible => localizer.rewards_error_redemption_not_eligible(),
            Self::LimitReached => localizer.rewards_error_redemption_limit_reached(),
            Self::AccountTooNew => localizer.rewards_error_redemption_account_too_new(),
            Self::CooldownNotElapsed => localizer.rewards_error_redemption_cooldown(),
            Self::NotEnoughPoints => localizer.rewards_error_redemption_not_enough_points(),
            Self::OptionNotAvailable => localizer.rewards_error_redemption_option_not_available(),
            Self::NoUsername => localizer.rewards_error_redemption_no_username(),
        }
    }
}

#[derive(Debug)]
pub enum UsernameError {
    LimitReached(RateLimitKey),
    Validation(UsernameValidationError),
    Internal(String),
}

impl fmt::Display for UsernameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UsernameError::LimitReached(key) => write!(f, "Username creation limit reached: {}", key.as_ref()),
            UsernameError::Validation(e) => write!(f, "{}", e),
            UsernameError::Internal(message) => write!(f, "{}", message),
        }
    }
}

impl Error for UsernameError {}

impl Localize for UsernameError {
    fn localize(&self, locale: &str) -> String {
        let localizer = LanguageLocalizer::new_with_language(locale);
        match self {
            Self::LimitReached(_) => localizer.rewards_error_username_limit_reached(),
            Self::Validation(UsernameValidationError::TooShort(min_length)) => localizer.rewards_error_username_too_short(*min_length),
            Self::Validation(UsernameValidationError::TooLong(max_length)) => localizer.rewards_error_username_too_long(*max_length),
            Self::Validation(UsernameValidationError::InvalidCharacters) => localizer.rewards_error_username_invalid_characters(),
            Self::Validation(UsernameValidationError::AlreadyTaken) => localizer.rewards_error_username_taken(),
            Self::Validation(UsernameValidationError::WalletHasUsername) => localizer.rewards_error_username_wallet_has_username(),
            Self::Internal(_) => localizer.errors_generic(),
        }
    }
}

impl From<UsernameValidationError> for UsernameError {
    fn from(error: UsernameValidationError) -> Self {
        UsernameError::Validation(error)
    }
}

impl UsernameError {
    pub fn internal(error: impl fmt::Display) -> Self {
        Self::Internal(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::Localize;

    use super::*;

    #[test]
    fn test_internal_errors_localize_to_generic_text() {
        let raw = "duplicate key value violates unique constraint \"usernames_pkey\"";
        let generic = LanguageLocalizer::new_with_language("en").errors_generic();

        assert_eq!(UsernameError::internal(raw).localize("en"), generic);
        assert_eq!(ReferralError::Internal(raw.to_string()).localize("en"), generic);
        assert_eq!(UsernameError::internal(raw).to_string(), raw);
    }

    #[test]
    fn test_redemption_errors_read_in_the_requested_language() {
        assert_eq!(RewardsRedemptionError::OptionNotAvailable.localize("de"), "Diese Prämie ist nicht mehr verfügbar.");
        assert_eq!(RewardsRedemptionError::NoUsername.localize("en"), "Create a username to redeem rewards.");
        assert_eq!(RewardsRedemptionError::LimitReached.to_string(), "Redemption limit reached", "logs keep the English reason");
    }

    #[test]
    fn test_username_errors_read_in_the_requested_language() {
        assert_eq!(UsernameError::from(UsernameValidationError::AlreadyTaken).localize("de"), "Dieser Benutzername ist bereits vergeben.");
        assert_eq!(UsernameError::from(UsernameValidationError::InvalidCharacters).localize("en"), "Username can only use the letters A–Z and the numbers 0–9.");
        assert_eq!(
            UsernameError::from(UsernameValidationError::TooShort(4)).localize("fr"),
            LanguageLocalizer::new_with_language("fr").rewards_error_username_too_short(4)
        );
        assert!(UsernameError::from(UsernameValidationError::TooLong(16)).localize("es").contains("16"));
        assert_eq!(
            UsernameError::LimitReached(RateLimitKey::UsernameCreationPerDeviceLimit).localize("en"),
            "Too many username attempts. Please try again later.",
            "the limit spans days and counts failed attempts, so it names no day"
        );
    }

    #[test]
    fn test_referral_errors_log_a_code_and_show_a_text() {
        let localizer = LanguageLocalizer::new_with_language("en");

        for (error, reason, text) in [
            (ReferralError::InvalidCode, "invalidCode", localizer.rewards_error_referral_code_not_exist()),
            (ReferralError::RewardsNotEnabled, "rewardsNotEnabled", localizer.rewards_error_referral_rewards_not_enabled()),
            (ReferralError::EligibilityExpired(7), "eligibilityExpired", localizer.rewards_error_referral_eligibility_expired(7)),
            (
                ReferralError::LimitReached(RateLimitKey::ReferralPerDeviceLimit),
                "referralPerDeviceLimit",
                "Too many referral code attempts. Please try again later.".to_string(),
            ),
            (ReferralError::RiskScoreExceeded, "riskScoreExceeded", localizer.rewards_error_referral_not_eligible()),
        ] {
            assert_eq!((error.to_string().as_str(), error.localize("en")), (reason, text));
        }
    }
}
