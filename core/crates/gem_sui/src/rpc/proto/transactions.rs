use std::str::FromStr;

use num_bigint::BigInt;
use serde_json::Value;

use super::json::decode_json_value;
use super::{Bcs, FieldMask, Owner, Status, Timestamp, Transaction, UserSignature};
use gem_encoding::protobuf::{proto_decode, proto_encode};

#[derive(Clone, Debug, Default)]
pub struct GetTransactionRequest {
    pub digest: Option<String>,
    pub read_mask: Option<FieldMask>,
}

proto_encode!(GetTransactionRequest {
    1 => digest: optional_string,
    2 => read_mask: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct GetTransactionResponse {
    pub transaction: Option<ExecutedTransaction>,
}

proto_decode!(GetTransactionResponse {
    1 => transaction: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct BatchGetTransactionsRequest {
    pub digests: Vec<String>,
    pub read_mask: Option<FieldMask>,
}

proto_encode!(BatchGetTransactionsRequest {
    1 => digests: repeated_string,
    2 => read_mask: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct BatchGetTransactionsResponse {
    pub transactions: Vec<GetTransactionResult>,
}

proto_decode!(BatchGetTransactionsResponse {
    1 => transactions: repeated_message,
});

#[derive(Clone, Debug, Default)]
pub enum GetTransactionResult {
    Transaction(Box<ExecutedTransaction>),
    Error(Status),
    #[default]
    Unknown,
}

proto_decode!(GetTransactionResult {
    1 => |value, field| *value = Self::Transaction(Box::new(field.message()?)),
    2 => |value, field| *value = Self::Error(field.message()?),
});

#[derive(Clone, Debug, Default)]
pub struct ExecuteTransactionRequest {
    pub transaction: Option<Transaction>,
    pub signatures: Vec<UserSignature>,
    pub read_mask: Option<FieldMask>,
}

proto_encode!(ExecuteTransactionRequest {
    1 => transaction: optional_message,
    2 => signatures: repeated_message,
    3 => read_mask: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct ExecuteTransactionResponse {
    pub transaction: Option<ExecutedTransaction>,
}

proto_decode!(ExecuteTransactionResponse {
    1 => transaction: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct SimulateTransactionRequest {
    pub transaction: Option<Transaction>,
    pub read_mask: Option<FieldMask>,
    pub checks: Option<TransactionChecks>,
}

impl SimulateTransactionRequest {
    pub fn new(transaction: Transaction) -> Self {
        Self {
            transaction: Some(transaction),
            read_mask: None,
            checks: None,
        }
    }
}

proto_encode!(SimulateTransactionRequest {
    1 => transaction: optional_message,
    2 => read_mask: optional_message,
    3 => checks: optional_enum_varint,
});

#[derive(Clone, Copy, Debug)]
pub enum TransactionChecks {
    Enabled = 0,
    Disabled = 1,
}

impl From<TransactionChecks> for u64 {
    fn from(value: TransactionChecks) -> Self {
        value as u64
    }
}

#[derive(Clone, Debug, Default)]
pub struct SimulateTransactionResponse {
    pub transaction: Option<ExecutedTransaction>,
    pub command_outputs: Vec<CommandResult>,
}

proto_decode!(SimulateTransactionResponse {
    1 => transaction: optional_message,
    2 => command_outputs: repeated_message,
});

#[derive(Clone, Debug, Default)]
pub struct CommandResult {
    pub return_values: Vec<CommandOutput>,
}

proto_decode!(CommandResult {
    1 => return_values: repeated_message,
});

#[derive(Clone, Debug, Default)]
pub struct CommandOutput {
    pub value: Option<Bcs>,
}

proto_decode!(CommandOutput {
    2 => value: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct ExecutedTransaction {
    pub digest: Option<String>,
    pub transaction: Option<Transaction>,
    pub effects: Option<TransactionEffects>,
    pub events: Option<TransactionEvents>,
    pub timestamp: Option<Timestamp>,
    pub balance_changes: Vec<BalanceChange>,
}

proto_decode!(ExecutedTransaction {
    1 => digest: optional_string,
    2 => transaction: optional_message,
    4 => effects: optional_message,
    5 => events: optional_message,
    7 => timestamp: optional_message,
    8 => balance_changes: repeated_message,
});

impl ExecutedTransaction {
    pub fn execution_success(&self) -> bool {
        self.effects.as_ref().is_some_and(TransactionEffects::execution_success)
    }

    pub fn execution_error(&self) -> Option<String> {
        self.effects.as_ref()?.execution_error()
    }
}

#[derive(Clone, Debug, Default)]
pub struct TransactionEffects {
    pub status: Option<ExecutionStatus>,
    pub gas_used: Option<GasCostSummary>,
    pub gas_object: Option<ChangedObject>,
}

proto_decode!(TransactionEffects {
    4 => status: optional_message,
    6 => gas_used: optional_message,
    8 => gas_object: optional_message,
});

impl TransactionEffects {
    pub fn execution_success(&self) -> bool {
        self.status.as_ref().and_then(|status| status.success).unwrap_or(false)
    }

    pub fn execution_error(&self) -> Option<String> {
        self.status.as_ref()?.error.as_ref()?.description.clone()
    }

    pub fn execution_error_kind(&self) -> Option<ExecutionErrorKind> {
        self.status.as_ref()?.error.as_ref().map(ExecutionError::kind)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ExecutionStatus {
    pub success: Option<bool>,
    pub error: Option<ExecutionError>,
}

proto_decode!(ExecutionStatus {
    1 => success: optional_bool,
    2 => error: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct ExecutionError {
    pub description: Option<String>,
    pub kind: Option<i32>,
}

impl ExecutionError {
    pub fn kind(&self) -> ExecutionErrorKind {
        ExecutionErrorKind::from_i32(self.kind.unwrap_or_default())
    }
}

proto_decode!(ExecutionError {
    1 => description: optional_string,
    3 => kind: optional_varint_i32,
});

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecutionErrorKind {
    Unknown,
    InsufficientGas,
}

impl ExecutionErrorKind {
    fn from_i32(value: i32) -> Self {
        match value {
            1 => Self::InsufficientGas,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GasCostSummary {
    pub computation_cost: Option<u64>,
    pub storage_cost: Option<u64>,
    pub storage_rebate: Option<u64>,
    pub non_refundable_storage_fee: Option<u64>,
}

proto_decode!(GasCostSummary {
    1 => computation_cost: optional_varint_u64,
    2 => storage_cost: optional_varint_u64,
    3 => storage_rebate: optional_varint_u64,
    4 => non_refundable_storage_fee: optional_varint_u64,
});

#[derive(Clone, Debug, Default)]
pub struct ChangedObject {
    pub input_owner: Option<Owner>,
    pub output_owner: Option<Owner>,
}

proto_decode!(ChangedObject {
    5 => input_owner: optional_message,
    9 => output_owner: optional_message,
});

#[derive(Clone, Debug, Default)]
pub struct BalanceChange {
    pub address: Option<String>,
    pub coin_type: Option<String>,
    pub amount: Option<BigInt>,
}

proto_decode!(BalanceChange {
    1 => |value, field| value.address = Some(field.string()?),
    2 => |value, field| value.coin_type = Some(field.string()?),
    3 => |value, field| value.amount = Some(BigInt::from_str(&field.string()?)?),
});

#[derive(Clone, Debug, Default)]
pub struct TransactionEvents {
    pub events: Vec<Event>,
}

proto_decode!(TransactionEvents {
    3 => events: repeated_message,
});

#[derive(Clone, Debug, Default)]
pub struct Event {
    pub package_id: Option<String>,
    pub event_type: Option<String>,
    pub json: Option<Value>,
}

proto_decode!(Event {
    1 => |value, field| value.package_id = Some(field.string()?),
    4 => |value, field| value.event_type = Some(field.string()?),
    6 => |value, field| value.json = Some(decode_json_value(field.bytes()?)?),
});

#[cfg(test)]
mod tests {
    use super::*;
    use gem_encoding::protobuf::{MessageDecode, MessageEncode, encode_message_field, encode_string_field};
    use primitives::hex;

    #[test]
    fn test_execute_transaction_response_decode() {
        let digest = "HgFLiBHYjYKhEh5NPY52Zm9bhwrs4W6AxE46gMU7nwhZ";
        let transaction = encode_string_field(1, digest);
        let response = encode_message_field(1, &transaction);

        assert_eq!(ExecuteTransactionResponse::decode(&response).unwrap().transaction.unwrap().digest.unwrap(), digest);
    }

    #[test]
    fn test_request_wire_bytes() {
        let transaction = Transaction::from_transaction_bcs(vec![1, 2, 3]);
        let read_mask = FieldMask::from_paths(["digest"]);
        let simulate = SimulateTransactionRequest {
            transaction: Some(transaction.clone()),
            read_mask: Some(read_mask.clone()),
            checks: Some(TransactionChecks::Disabled),
        };
        let execute = ExecuteTransactionRequest {
            transaction: Some(transaction),
            signatures: vec![UserSignature {
                bcs: Some(Bcs::new("UserSignatureBytes", vec![0xaa, 0xbb])),
                scheme: Some(0),
            }],
            read_mask: Some(read_mask),
        };

        assert_eq!(hex::encode(simulate.encode()), "0a180a160a0f5472616e73616374696f6e44617461120301020312080a066469676573741801");
        assert_eq!(
            hex::encode(execute.encode()),
            "0a180a160a0f5472616e73616374696f6e446174611203010203121c0a180a12557365725369676e617475726542797465731202aabb10001a080a06646967657374"
        );
    }
}
