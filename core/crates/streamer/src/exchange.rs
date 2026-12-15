use lapin::ExchangeKind;
use strum::{Display, EnumIter, IntoEnumIterator};

use crate::QueueName;

#[derive(Debug, Clone, EnumIter, Display)]
#[strum(serialize_all = "snake_case")]
pub enum ExchangeName {
    NewAddresses,
}

impl ExchangeName {
    pub fn all() -> Vec<ExchangeName> {
        ExchangeName::iter().collect()
    }

    pub fn kind(&self) -> ExchangeKind {
        match self {
            ExchangeName::NewAddresses => ExchangeKind::Topic,
        }
    }

    pub fn queues(&self) -> Vec<QueueName> {
        match self {
            ExchangeName::NewAddresses => vec![QueueName::FetchTokenAssociations, QueueName::FetchCoinAssociations, QueueName::FetchAddressTransactions, QueueName::FetchNftAssociations],
        }
    }
}
