use gem_client::{Target, build_path_with_query};

use crate::model::{NftQuery, TokenTransfersQuery, TransactionsQuery};

#[derive(Clone, Debug)]
pub enum BlockscoutTarget {
    Address { chain_id: u64, address: String },
    Transactions { chain_id: u64, address: String, query: TransactionsQuery },
    TokenTransfers { chain_id: u64, address: String, query: TokenTransfersQuery },
    TokenBalances { chain_id: u64, address: String },
    AddressNfts { chain_id: u64, address: String, query: NftQuery },
    Token { chain_id: u64, address: String },
    TokenInstance { chain_id: u64, address: String, token_id: String },
}

impl Target for BlockscoutTarget {
    fn path(&self) -> String {
        match self {
            Self::Address { chain_id, address } => format!("/{chain_id}/api/v2/addresses/{address}"),
            Self::Transactions { chain_id, address, query } => build_path_with_query(&format!("/{chain_id}/api/v2/addresses/{address}/transactions"), query),
            Self::TokenTransfers { chain_id, address, query } => build_path_with_query(&format!("/{chain_id}/api/v2/addresses/{address}/token-transfers"), query),
            Self::TokenBalances { chain_id, address } => format!("/{chain_id}/api/v2/addresses/{address}/token-balances"),
            Self::AddressNfts { chain_id, address, query } => build_path_with_query(&format!("/{chain_id}/api/v2/addresses/{address}/nft"), query),
            Self::Token { chain_id, address } => format!("/{chain_id}/api/v2/tokens/{address}"),
            Self::TokenInstance { chain_id, address, token_id } => format!("/{chain_id}/api/v2/tokens/{address}/instances/{token_id}"),
        }
    }
}
