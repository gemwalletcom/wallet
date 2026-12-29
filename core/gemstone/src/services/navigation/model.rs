use primitives::PaymentLink;
use uniffi::{Lift, Lower, RustBuffer};

use crate::payment::GemPaymentRecipient;
use crate::services::amount::GemAmountRequest;
use crate::services::error::GemServiceError;
use crate::services::transfer::GemTransferData;

#[derive(Debug, Clone, uniffi::Enum)]
#[allow(clippy::large_enum_variant)]
pub enum GemNavigationRecord {
    AmountRequest { request: GemAmountRequest },
    PaymentRecipient { payment: GemPaymentRecipient },
    PaymentLink { link: PaymentLink },
    TransferData { data: GemTransferData },
}

#[uniffi::export]
pub fn encode_navigation_record(record: GemNavigationRecord) -> Vec<u8> {
    <GemNavigationRecord as Lower<crate::UniFfiTag>>::lower_into_rust_buffer(record).destroy_into_vec()
}

#[uniffi::export]
pub fn decode_navigation_record(bytes: Vec<u8>) -> Result<GemNavigationRecord, GemServiceError> {
    <GemNavigationRecord as Lift<crate::UniFfiTag>>::try_lift_from_rust_buffer(RustBuffer::from_vec(bytes)).map_err(|error| GemServiceError::InvalidInput { msg: error.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::transfer::GemRecipient;

    #[test]
    fn test_a_navigation_record_round_trips_and_trailing_bytes_are_rejected() {
        let payment = GemPaymentRecipient {
            recipient: GemRecipient {
                address: "0x1".to_string(),
                name: Some("Gem".to_string()),
                memo: None,
                references: vec!["ref".to_string()],
            },
            amount: Some("10".to_string()),
        };
        let mut bytes = encode_navigation_record(GemNavigationRecord::PaymentRecipient { payment: payment.clone() });

        match decode_navigation_record(bytes.clone()).unwrap() {
            GemNavigationRecord::PaymentRecipient { payment: decoded } => assert_eq!(decoded, payment),
            record => panic!("unexpected record {record:?}"),
        }

        bytes.push(0);
        assert!(decode_navigation_record(bytes).is_err());
        assert!(decode_navigation_record(vec![0, 0, 0, 9]).is_err());
    }
}
