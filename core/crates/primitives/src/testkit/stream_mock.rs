use crate::{AssetId, Chain, StreamTransactionsUpdate, TransactionId, WalletId};

impl StreamTransactionsUpdate {
    pub fn mock(address: &str, chain: Chain, hash: &str) -> Self {
        Self {
            wallet_id: WalletId::Multicoin(address.to_string()),
            transactions: vec![TransactionId::new(chain, hash.to_string())],
            asset_ids: vec![AssetId::from_chain(chain)],
            details: None,
        }
    }
}
