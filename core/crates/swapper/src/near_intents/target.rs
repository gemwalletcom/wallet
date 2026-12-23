use gem_client::{Target, build_path_with_query};

use super::model::{ExplorerTransactionsQuery, StatusQuery};

#[derive(Clone, Debug)]
pub enum NearIntentsTarget {
    Quote,
    Status { query: StatusQuery },
}

impl Target for NearIntentsTarget {
    fn path(&self) -> String {
        match self {
            Self::Quote => "/v0/quote".to_string(),
            Self::Status { query } => build_path_with_query("/v0/status", query),
        }
    }
}

#[derive(Clone, Debug)]
pub enum NearIntentsExplorerTarget {
    Transactions { query: ExplorerTransactionsQuery },
}

impl Target for NearIntentsExplorerTarget {
    fn path(&self) -> String {
        match self {
            Self::Transactions { query } => build_path_with_query("/api/v0/transactions", query),
        }
    }
}
