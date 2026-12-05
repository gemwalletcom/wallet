use gem_jsonrpc::types::ToJsonRpcRequest;
use serde_json::json;

use crate::method;
use crate::models::PathFindRequest;

#[derive(Clone, Debug)]
pub enum XrpRpc {
    GetAccountInfo { address: String },
    GetValidatedAccountInfo { address: String },
    GetAccountObjects { address: String },
    GetAccountTransactions { address: String, limit: usize },
    GetLedgerAccountTransactions { address: String, ledger_index: u64 },
    FindPaths(PathFindRequest),
    GetFees,
    GetLedger { index: u64 },
    GetLatestValidatedLedger,
    GetServerInfo,
    GetTransaction { hash: String },
    SubmitTransaction { data: String },
}

impl ToJsonRpcRequest for XrpRpc {
    fn method(&self) -> &'static str {
        match self {
            Self::GetAccountInfo { .. } | Self::GetValidatedAccountInfo { .. } => method::ACCOUNT_INFO,
            Self::GetAccountObjects { .. } => method::ACCOUNT_OBJECTS,
            Self::GetAccountTransactions { .. } | Self::GetLedgerAccountTransactions { .. } => method::ACCOUNT_TRANSACTIONS,
            Self::FindPaths(_) => method::RIPPLE_PATH_FIND,
            Self::GetFees => method::FEE,
            Self::GetLedger { .. } | Self::GetLatestValidatedLedger => method::LEDGER,
            Self::GetServerInfo => method::SERVER_INFO,
            Self::GetTransaction { .. } => method::TRANSACTION,
            Self::SubmitTransaction { .. } => method::SUBMIT,
        }
    }

    fn params(&self) -> serde_json::Value {
        match self {
            Self::GetAccountInfo { address } => json!([{
                "account": address,
                "ledger_index": "current"
            }]),
            Self::GetValidatedAccountInfo { address } => json!([{
                "account": address,
                "ledger_index": "validated"
            }]),
            Self::GetAccountObjects { address } => json!([{
                "account": address,
                "type": "state",
                "ledger_index": "validated"
            }]),
            Self::GetAccountTransactions { address, limit } => json!([{
                "account": address,
                "api_version": 2,
                "limit": limit,
                "ledger_index_max": -1,
                "ledger_index_min": -1
            }]),
            Self::GetLedgerAccountTransactions { address, ledger_index } => json!([{
                "account": address,
                "api_version": 2,
                "ledger_index": ledger_index
            }]),
            Self::FindPaths(request) => json!([request]),
            Self::GetFees => json!([{}]),
            Self::GetLedger { index } => json!([{
                "ledger_index": index,
                "transactions": true,
                "expand": true
            }]),
            Self::GetLatestValidatedLedger => json!([{"ledger_index": "validated"}]),
            Self::GetServerInfo => json!([{}]),
            Self::GetTransaction { hash } => json!([{"transaction": hash}]),
            Self::SubmitTransaction { data } => json!([{
                "tx_blob": data,
                "fail_hard": false
            }]),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    fn assert_request(rpc: XrpRpc, method: &str, params: serde_json::Value) {
        let request = rpc.to_jsonrpc_request(42);
        assert_eq!(request.id, 42);
        assert_eq!(request.method, method);
        assert_eq!(request.params, params);
    }

    #[test]
    fn builds_account_transactions_request() {
        let request = XrpRpc::GetAccountTransactions { address: "rAddress".into(), limit: 25 }.to_jsonrpc_request(42);
        let expected: Value = serde_json::from_str(include_str!("../testdata/account_transactions_request.json")).unwrap();

        assert_eq!(serde_json::to_value(request).unwrap(), expected);
    }

    #[test]
    fn builds_broadcast_request_without_fail_hard() {
        assert_request(XrpRpc::SubmitTransaction { data: "signed-transaction".into() }, method::SUBMIT, json!([{"tx_blob": "signed-transaction", "fail_hard": false}]));
    }

    #[test]
    fn builds_validated_account_info_request() {
        assert_request(
            XrpRpc::GetValidatedAccountInfo { address: "rAccount".into() },
            method::ACCOUNT_INFO,
            json!([{"account": "rAccount", "ledger_index": "validated"}]),
        );
    }

    #[test]
    fn builds_latest_validated_ledger_request() {
        assert_request(XrpRpc::GetLatestValidatedLedger, method::LEDGER, json!([{"ledger_index": "validated"}]));
    }
}
