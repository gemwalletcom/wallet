use alloy_primitives::hex;
use gem_jsonrpc::types::ToJsonRpcRequest;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Value, json};
use strum::Display;

use crate::method;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionObject {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "gasPrice")]
    pub gas_price: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "maxFeePerGas")]
    pub max_fee_per_gas: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "maxPriorityFeePerGas")]
    pub max_priority_fee_per_gas: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(serialize_with = "serialize_calldata")]
    pub data: String,
}

fn serialize_calldata<S: Serializer>(value: &str, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(if value.is_empty() { "0x" } else { value })
}

impl TransactionObject {
    pub fn new_call(to: &str, data: Vec<u8>) -> Self {
        Self {
            from: None,
            to: to.to_string(),
            gas: None,
            gas_price: None,
            max_fee_per_gas: None,
            max_priority_fee_per_gas: None,
            value: None,
            data: hex::encode_prefixed(data),
        }
    }

    pub fn new_call_to_value(to: &str, value: &str, data: Vec<u8>) -> Self {
        Self {
            value: Some(value.to_string()),
            ..Self::new_call(to, data)
        }
    }

    pub fn new_call_with_from(from: &str, to: &str, data: Vec<u8>) -> Self {
        Self {
            from: Some(from.to_string()),
            ..Self::new_call(to, data)
        }
    }
}

#[derive(Debug, Clone, Display)]
#[strum(serialize_all = "lowercase")]
pub enum BlockParameter {
    #[strum(to_string = "0x{0:x}")]
    Number(u64),
    Latest,
    Earliest,
    Pending,
    Safe,
    Finalized,
}

#[derive(Debug, Clone)]
pub enum EthereumRpc {
    BlockNumber,
    Call {
        transaction: TransactionObject,
        block: BlockParameter,
    },
    CallWithBalance {
        transaction: TransactionObject,
        block: BlockParameter,
        address: String,
        balance: String,
    },
    ChainId,
    EstimateGas {
        transaction: Value,
        block: BlockParameter,
    },
    FeeHistory {
        blocks: u64,
        reward_percentiles: Vec<u64>,
    },
    GasPrice,
    GetBalance {
        address: String,
        block: BlockParameter,
    },
    GetBlockByNumber {
        block: BlockParameter,
        include_transactions: bool,
    },
    GetBlockReceipts {
        block: BlockParameter,
    },
    GetCode {
        address: String,
        block: BlockParameter,
    },
    GetLogs {
        address: String,
        topic: String,
        from_block: u64,
        to_block: u64,
    },
    GetTransactionByHash {
        hash: String,
    },
    GetTransactionCount {
        address: String,
        block: BlockParameter,
    },
    GetTransactionReceipt {
        hash: String,
    },
    SendRawTransaction {
        data: String,
    },
    TraceCall {
        transaction: TransactionObject,
        block: BlockParameter,
    },
}

impl EthereumRpc {
    pub fn call(to: &str, data: Vec<u8>) -> Self {
        Self::Call {
            transaction: TransactionObject::new_call(to, data),
            block: BlockParameter::Latest,
        }
    }
}

impl ToJsonRpcRequest for EthereumRpc {
    fn method(&self) -> &'static str {
        match self {
            Self::BlockNumber => method::ETH_BLOCK_NUMBER,
            Self::Call { .. } | Self::CallWithBalance { .. } => method::ETH_CALL,
            Self::ChainId => method::ETH_CHAIN_ID,
            Self::EstimateGas { .. } => method::ETH_ESTIMATE_GAS,
            Self::FeeHistory { .. } => method::ETH_FEE_HISTORY,
            Self::GasPrice => method::ETH_GAS_PRICE,
            Self::GetBalance { .. } => method::ETH_GET_BALANCE,
            Self::GetBlockByNumber { .. } => method::ETH_GET_BLOCK_BY_NUMBER,
            Self::GetBlockReceipts { .. } => method::ETH_GET_BLOCK_RECEIPTS,
            Self::GetCode { .. } => method::ETH_GET_CODE,
            Self::GetLogs { .. } => method::ETH_GET_LOGS,
            Self::GetTransactionByHash { .. } => method::ETH_GET_TRANSACTION_BY_HASH,
            Self::GetTransactionCount { .. } => method::ETH_GET_TRANSACTION_COUNT,
            Self::GetTransactionReceipt { .. } => method::ETH_GET_TRANSACTION_RECEIPT,
            Self::SendRawTransaction { .. } => method::ETH_SEND_RAW_TRANSACTION,
            Self::TraceCall { .. } => method::TRACE_CALL,
        }
    }

    fn params(&self) -> Value {
        match self {
            Self::BlockNumber | Self::ChainId | Self::GasPrice => json!([]),
            Self::Call { transaction, block } => json!([transaction, block.to_string()]),
            Self::CallWithBalance { transaction, block, address, balance } => json!([transaction, block.to_string(), { address.as_str(): { "balance": balance } }]),
            Self::EstimateGas { transaction, block } => json!([transaction, block.to_string()]),
            Self::FeeHistory { blocks, reward_percentiles } => {
                json!([format!("0x{blocks:x}"), BlockParameter::Latest.to_string(), reward_percentiles])
            }
            Self::GetBalance { address, block } | Self::GetCode { address, block } | Self::GetTransactionCount { address, block } => {
                json!([address, block.to_string()])
            }
            Self::GetBlockByNumber { block, include_transactions } => json!([block.to_string(), include_transactions]),
            Self::GetBlockReceipts { block } => json!([block.to_string()]),
            Self::GetLogs { address, topic, from_block, to_block } => json!([{
                "address": address,
                "topics": [topic],
                "fromBlock": BlockParameter::Number(*from_block).to_string(),
                "toBlock": BlockParameter::Number(*to_block).to_string(),
            }]),
            Self::GetTransactionByHash { hash } | Self::GetTransactionReceipt { hash } | Self::SendRawTransaction { data: hash } => json!([hash]),
            Self::TraceCall { transaction, block } => json!([transaction, ["trace", "stateDiff"], block.to_string()]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_request(rpc: EthereumRpc, method: &str, params: Value) {
        let request = rpc.to_jsonrpc_request(42);
        assert_eq!(request.id, 42);
        assert_eq!(request.method, method);
        assert_eq!(request.params, params);
    }

    #[test]
    fn test_encode_call() {
        let request = TransactionObject::new_call_with_from("0x46340b20830761efd32832a74d7169b29feb9758", "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", vec![]);
        let encoded = serde_json::to_string(&request).unwrap();

        assert_eq!(encoded, r#"{"from":"0x46340b20830761efd32832a74d7169b29feb9758","to":"0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48","data":"0x"}"#);
    }

    #[test]
    fn test_serialize_empty_calldata_as_0x() {
        let transaction = TransactionObject {
            data: String::new(),
            ..TransactionObject::new_call("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", vec![])
        };

        assert_eq!(serde_json::to_string(&transaction).unwrap(), r#"{"to":"0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48","data":"0x"}"#);
    }

    #[test]
    fn builds_call_request() {
        assert_request(EthereumRpc::call("0x1234", vec![0xab, 0xcd]), method::ETH_CALL, json!([{"to": "0x1234", "data": "0xabcd"}, "latest"]));
    }

    #[test]
    fn builds_call_with_balance_request() {
        assert_request(
            EthereumRpc::CallWithBalance {
                transaction: TransactionObject::new_call_with_from("0x5678", "0x1234", vec![0xab]),
                block: BlockParameter::Latest,
                address: "0x5678".into(),
                balance: "0x2a".into(),
            },
            method::ETH_CALL,
            json!([{"from": "0x5678", "to": "0x1234", "data": "0xab"}, "latest", {"0x5678": {"balance": "0x2a"}}]),
        );
    }

    #[test]
    fn encodes_block_quantities_as_hex() {
        assert_request(
            EthereumRpc::GetBlockByNumber {
                block: BlockParameter::Number(26),
                include_transactions: true,
            },
            method::ETH_GET_BLOCK_BY_NUMBER,
            json!(["0x1a", true]),
        );
        assert_request(
            EthereumRpc::GetBlockByNumber {
                block: BlockParameter::Latest,
                include_transactions: false,
            },
            method::ETH_GET_BLOCK_BY_NUMBER,
            json!(["latest", false]),
        );
    }

    #[test]
    fn builds_fee_history_request() {
        assert_request(
            EthereumRpc::FeeHistory {
                blocks: 10,
                reward_percentiles: vec![25, 75],
            },
            method::ETH_FEE_HISTORY,
            json!(["0xa", "latest", [25, 75]]),
        );
    }

    #[test]
    fn builds_logs_request() {
        assert_request(
            EthereumRpc::GetLogs {
                address: "0x1234".into(),
                topic: "0xabcd".into(),
                from_block: 26,
                to_block: 1026,
            },
            method::ETH_GET_LOGS,
            json!([{"address": "0x1234", "topics": ["0xabcd"], "fromBlock": "0x1a", "toBlock": "0x402"}]),
        );
    }

    #[test]
    fn builds_broadcast_request() {
        assert_request(EthereumRpc::SendRawTransaction { data: "0xsigned".into() }, method::ETH_SEND_RAW_TRANSACTION, json!(["0xsigned"]));
    }
}
