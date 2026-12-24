use crate::TransactionInputType;

#[derive(Debug, Clone)]
pub struct TransactionPreloadInput {
    pub input_type: TransactionInputType,
    pub sender_address: String,
    pub destination_address: String,
    pub references: Vec<String>,
}

impl TransactionPreloadInput {
    pub fn swap_deposit_as_transfer(self) -> Self {
        let Some((asset, deposit)) = self.input_type.swap_deposit() else {
            return self;
        };
        Self {
            input_type: TransactionInputType::Transfer { asset: asset.clone() },
            destination_address: deposit.to.clone(),
            ..self
        }
    }

    pub fn get_website(&self) -> Option<String> {
        match &self.input_type {
            TransactionInputType::Generic { metadata: app_metadata, .. } => Some(app_metadata.url.clone()),
            TransactionInputType::Payment { invoice, .. } => Some(invoice.link.url()),
            _ => None,
        }
    }
}
