use std::collections::HashMap;

use gem_client::{Target, build_path_with_query};
use serde::Serialize;

use crate::models::{TraceByAddressQuery, TraceByBlockQuery, TraceByMessageQuery, TraceByTransactionQuery};

const ACTIONS_VERSION_HEADER: &str = "X-Actions-Version";
const ACTIONS_VERSION: &str = "5";
const JETTON_WALLETS_LIMIT: usize = 100;
const NFT_ITEMS_LIMIT: usize = 1000;

#[derive(Clone, Debug)]
pub enum TonCenterTarget {
    GetMasterchainInfo,
    GetDnsRecords { domain: String },
    GetJettonMasters { address: String },
    GetAddressInformation { address: String },
    GetWalletInformation { address: String },
    SendBoc,
    EmulateTonConnect,
    RunGetMethod,
    GetTracesByMessage { query: TraceByMessageQuery },
    GetTracesByTransaction { query: TraceByTransactionQuery },
    GetTracesByBlock { query: TraceByBlockQuery },
    GetTracesByAddress { query: TraceByAddressQuery },
    GetJettonWallets { owner: String },
    GetNftItemsByOwner { owner: String },
    GetNftItem { address: String },
    GetNftCollection { address: String },
}

impl Target for TonCenterTarget {
    fn path(&self) -> String {
        match self {
            Self::GetMasterchainInfo => "/api/v3/masterchainInfo".to_string(),
            Self::GetDnsRecords { domain } => build_path_with_query("/api/v3/dns/records", &[("domain", domain.as_str()), ("limit", "1")]),
            Self::GetJettonMasters { address } => build_path_with_query("/api/v3/jetton/masters", &[("address", address)]),
            Self::GetAddressInformation { address } => build_path_with_query("/api/v3/addressInformation", &[("address", address)]),
            Self::GetWalletInformation { address } => build_path_with_query("/api/v3/walletInformation", &[("address", address)]),
            Self::SendBoc => "/api/v3/message".to_string(),
            Self::EmulateTonConnect => "/api/emulate/v1/emulateTonConnect".to_string(),
            Self::RunGetMethod => "/api/v3/runGetMethod".to_string(),
            Self::GetTracesByMessage { query } => build_path_with_query("/api/v3/traces", query),
            Self::GetTracesByTransaction { query } => build_path_with_query("/api/v3/traces", query),
            Self::GetTracesByBlock { query } => build_path_with_query("/api/v3/traces", query),
            Self::GetTracesByAddress { query } => build_path_with_query("/api/v3/traces", query),
            Self::GetJettonWallets { owner } => build_path_with_query(
                "/api/v3/jetton/wallets",
                &OwnerQuery {
                    owner_address: owner,
                    limit: JETTON_WALLETS_LIMIT,
                    offset: 0,
                },
            ),
            Self::GetNftItemsByOwner { owner } => build_path_with_query(
                "/api/v3/nft/items",
                &OwnerQuery {
                    owner_address: owner,
                    limit: NFT_ITEMS_LIMIT,
                    offset: 0,
                },
            ),
            Self::GetNftItem { address } => build_path_with_query("/api/v3/nft/items", &[("address", address)]),
            Self::GetNftCollection { address } => build_path_with_query("/api/v3/nft/collections", &[("collection_address", address)]),
        }
    }

    fn headers(&self) -> HashMap<String, String> {
        match self {
            Self::EmulateTonConnect => HashMap::from([(ACTIONS_VERSION_HEADER.to_string(), ACTIONS_VERSION.to_string())]),
            _ => HashMap::new(),
        }
    }
}

#[derive(Serialize)]
struct OwnerQuery<'a> {
    owner_address: &'a str,
    limit: usize,
    offset: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_an_address_with_plus_reaches_toncenter_encoded() {
        let address = "EQAuaQQMX8BER+YJpXJ2LWfF7GVVvtXLs4o0w9Y+wDJuAMzF".to_string();
        let encoded = "EQAuaQQMX8BER%2BYJpXJ2LWfF7GVVvtXLs4o0w9Y%2BwDJuAMzF";

        for (target, expected) in [
            (TonCenterTarget::GetJettonMasters { address: address.clone() }, format!("/api/v3/jetton/masters?address={encoded}")),
            (TonCenterTarget::GetAddressInformation { address: address.clone() }, format!("/api/v3/addressInformation?address={encoded}")),
            (TonCenterTarget::GetWalletInformation { address: address.clone() }, format!("/api/v3/walletInformation?address={encoded}")),
            (TonCenterTarget::GetJettonWallets { owner: address.clone() }, format!("/api/v3/jetton/wallets?owner_address={encoded}&limit=100&offset=0")),
            (TonCenterTarget::GetNftItemsByOwner { owner: address.clone() }, format!("/api/v3/nft/items?owner_address={encoded}&limit=1000&offset=0")),
            (TonCenterTarget::GetNftItem { address: address.clone() }, format!("/api/v3/nft/items?address={encoded}")),
            (TonCenterTarget::GetNftCollection { address }, format!("/api/v3/nft/collections?collection_address={encoded}")),
        ] {
            assert_eq!(target.path(), expected);
        }
        assert_eq!(TonCenterTarget::GetDnsRecords { domain: "gem.ton".to_string() }.path(), "/api/v3/dns/records?domain=gem.ton&limit=1");
    }
}
