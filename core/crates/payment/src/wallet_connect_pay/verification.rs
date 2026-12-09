const COMPLETE: &str = "IC_COMPLETE";
const ERROR: &str = "IC_ERROR";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentVerificationOutcome {
    Complete,
    Error,
    Ignored,
}

pub fn verification_outcome(message_type: &str) -> PaymentVerificationOutcome {
    match message_type {
        COMPLETE => PaymentVerificationOutcome::Complete,
        ERROR => PaymentVerificationOutcome::Error,
        _ => PaymentVerificationOutcome::Ignored,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_the_form_reports_completion_and_failure() {
        assert_eq!(verification_outcome("IC_COMPLETE"), PaymentVerificationOutcome::Complete);
        assert_eq!(verification_outcome("IC_ERROR"), PaymentVerificationOutcome::Error);
        assert_eq!(verification_outcome("IC_PROGRESS"), PaymentVerificationOutcome::Ignored);
        assert_eq!(verification_outcome(""), PaymentVerificationOutcome::Ignored);
    }
}
