use super::signer_mock::{TEST_EVM_RECIPIENT, TEST_EVM_SENDER};
use crate::{AssetId, ScanAddressTarget, ScanTransactionPayload, TransactionType};

impl ScanTransactionPayload {
    pub fn mock_with_assets(origin: AssetId, target: AssetId) -> Self {
        Self {
            origin: ScanAddressTarget {
                asset_id: origin,
                address: TEST_EVM_SENDER.to_string(),
            },
            target: ScanAddressTarget {
                asset_id: target,
                address: TEST_EVM_RECIPIENT.to_string(),
            },
            website: None,
            transaction_type: TransactionType::Transfer,
        }
    }
}
