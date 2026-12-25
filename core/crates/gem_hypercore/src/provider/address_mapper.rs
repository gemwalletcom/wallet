use primitives::AddressStatus;

use crate::models::user::MultiSigSigners;

pub fn map_address_status(signers: Option<&MultiSigSigners>) -> Vec<AddressStatus> {
    match signers {
        Some(signers) if !signers.authorized_users.is_empty() => vec![AddressStatus::ExternallyControlled],
        Some(_) | None => vec![],
    }
}
