use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use num_bigint::BigInt;
use primitives::{Asset, PaymentInvoice, RecentActivityType, TransactionFee, TransactionInputType, TransactionLoadMetadata, TransactionType, TransferDataExtra, WalletId};

use super::{GemPendingTransactionInput, GemRecentActivity, GemRecentActivityScope, GemRecentActivityService, GemRecentActivityStore, GemRecipient, GemTransferData};
use crate::services::error::GemServiceError;
use crate::services::wallet::testkit::MemoryWalletStore;
use crate::services::wallet_session::GemWalletSessionService;

impl GemTransferData {
    pub fn mock(input_type: TransactionInputType) -> Self {
        Self {
            input_type,
            recipient: GemRecipient {
                address: "recipient".to_string(),
                name: None,
                memo: Some("memo".to_string()),
                references: vec![],
            },
            value: BigInt::from(10),
            use_max_amount: false,
        }
    }

    pub fn mock_payment(asset: Asset, invoice: PaymentInvoice) -> Self {
        Self::mock(TransactionInputType::Payment {
            asset,
            invoice,
            extra: TransferDataExtra::mock(),
        })
    }
}

impl GemPendingTransactionInput {
    pub fn mock(input_type: TransactionInputType, transaction_type: TransactionType, hash: &str, transaction_index: usize, transaction_count: usize) -> Self {
        Self {
            sender: "sender".to_string(),
            transfer: GemTransferData::mock(input_type),
            value: BigInt::from(99),
            transaction_type,
            sequence: None,
            hash: hash.to_string(),
            fee: TransactionFee::mock_with_fee(1),
            network_fee: BigInt::from(1),
            metadata: TransactionLoadMetadata::None,
            simulation: None,
            transaction_index,
            transaction_count,
        }
    }
}

impl GemRecentActivityService {
    pub fn mock(store: Arc<dyn GemRecentActivityStore>, wallet_id: Option<WalletId>) -> Self {
        let session = Arc::new(GemWalletSessionService::mock(Arc::new(MemoryWalletStore::default()), wallet_id));
        Self::new(store, session)
    }
}

#[derive(Default)]
pub struct MemoryRecentActivityStore {
    pub added: Mutex<Vec<(GemRecentActivity, WalletId)>>,
}

#[async_trait]
impl GemRecentActivityStore for MemoryRecentActivityStore {
    async fn add(&self, activity: GemRecentActivity, wallet_id: WalletId) -> Result<(), GemServiceError> {
        self.added.lock().unwrap().push((activity, wallet_id));
        Ok(())
    }
    async fn clear(&self, scope: GemRecentActivityScope, types: Vec<RecentActivityType>) -> Result<(), GemServiceError> {
        self.added.lock().unwrap().retain(|(activity, owner)| {
            !types.contains(&activity.activity_type)
                || match &scope {
                    GemRecentActivityScope::Wallet { wallet_id } => wallet_id != owner,
                    GemRecentActivityScope::AllWallets => false,
                }
        });
        Ok(())
    }
}
