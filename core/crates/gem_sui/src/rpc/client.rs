use std::{error::Error, str::FromStr, sync::Arc};

use gem_encoding::decode_base64;
use gem_encoding::protobuf::{MessageDecode, MessageEncode, decode_grpc_message, encode_grpc_message};
use gem_jsonrpc::grpc::GrpcTransport;
use serde::de::DeserializeOwned;

use super::mapper::{map_address_signers, map_batch_objects};
use super::proto::{
    self as proto, BatchGetObjectsRequest, ExecuteTransactionRequest, ExecuteTransactionResponse, FieldMask, GetBalanceRequest, GetBalanceResponse, GetCheckpointRequest, GetCheckpointResponse, GetCoinInfoRequest, GetCoinInfoResponse,
    GetEpochRequest, GetEpochResponse, GetFunctionRequest, GetFunctionResponse, GetObjectRequest, GetObjectResponse, GetServiceInfoRequest, GetServiceInfoResponse, GetTransactionRequest, GetTransactionResponse, ListBalancesRequest,
    ListBalancesResponse, ListOwnedObjectsRequest, ListOwnedObjectsResponse, SimulateTransactionRequest, SimulateTransactionResponse, Transaction as GrpcTransaction, TransactionChecks, UserSignature as GrpcUserSignature, WithMut,
};
use crate::models::AddressAliases;
use crate::types::{Address, GasPayment, Transaction, TransactionKind, UserSignature};
use crate::{SUI_COIN_TYPE, SUI_COIN_TYPE_FULL};

const TRANSACTION_READ_MASK: &[&str] = &[
    "digest",
    "transaction.kind",
    "transaction.sender",
    "effects.gas_used",
    "effects.status",
    "effects.gas_object",
    "events.events.package_id",
    "events.events.event_type",
    "events.events.json",
    "balance_changes",
    "timestamp",
];

pub(crate) const PATH_GET_EPOCH: &str = "/sui.rpc.v2.LedgerService/GetEpoch";
const PATH_GET_OBJECT: &str = "/sui.rpc.v2.LedgerService/GetObject";
const PATH_BATCH_GET_OBJECTS: &str = "/sui.rpc.v2.LedgerService/BatchGetObjects";
pub(crate) const PATH_LIST_BALANCES: &str = "/sui.rpc.v2.StateService/ListBalances";
pub(super) const PATH_LIST_OWNED_OBJECTS: &str = "/sui.rpc.v2.StateService/ListOwnedObjects";
pub(super) const PATH_SIMULATE_TRANSACTION: &str = "/sui.rpc.v2.TransactionExecutionService/SimulateTransaction";
pub(crate) const PATH_EXECUTE_TRANSACTION: &str = "/sui.rpc.v2.TransactionExecutionService/ExecuteTransaction";

#[derive(Clone, Debug)]
pub struct SuiClient {
    endpoint: String,
    transport: Option<Arc<dyn GrpcTransport>>,
}

impl SuiClient {
    pub fn new_with_transport(endpoint: impl Into<String>, transport: Arc<dyn GrpcTransport>) -> Self {
        Self {
            endpoint: endpoint.into(),
            transport: Some(transport),
        }
    }

    pub(super) async fn grpc_unary<Req, Resp>(&self, path: &str, request: Req) -> Result<Resp, Box<dyn Error + Send + Sync>>
    where
        Req: MessageEncode,
        Resp: MessageDecode,
    {
        let transport = self.transport.as_ref().ok_or("missing Sui gRPC transport")?;
        let body = encode_grpc_message(&request);
        let response = transport.unary(&self.endpoint, path, body).await?;
        decode_grpc_message(&response).map_err(|error| format!("Sui gRPC decode failed for {path}: {error}").into())
    }

    pub async fn inspect_transaction_block(&self, sender: &str, tx_data: &[u8]) -> Result<SimulateTransactionResponse, Box<dyn Error + Send + Sync>> {
        let transaction = decode_inspect_transaction_bytes(sender, tx_data)?;
        let request = SimulateTransactionRequest::new(transaction).with(|request| {
            request.read_mask = Some(FieldMask::from_paths(["transaction.effects.gas_used", "transaction.effects.status", "command_outputs.return_values.value"]));
            request.checks = Some(TransactionChecks::Disabled);
        });
        self.grpc_unary(PATH_SIMULATE_TRANSACTION, request).await
    }

    pub async fn get_balance(&self, address: &str, coin_type: &str) -> Result<GetBalanceResponse, Box<dyn Error + Send + Sync>> {
        let request = GetBalanceRequest {
            owner: Some(address.to_string()),
            coin_type: Some(coin_type.to_string()),
        };
        self.grpc_unary("/sui.rpc.v2.StateService/GetBalance", request).await
    }

    pub async fn get_all_balances(&self, address: String) -> Result<Vec<proto::balances::Balance>, Box<dyn Error + Send + Sync>> {
        let mut request = ListBalancesRequest {
            owner: Some(address),
            page_size: Some(1000),
            ..Default::default()
        };
        let mut balances = Vec::new();

        loop {
            let response: ListBalancesResponse = self.grpc_unary(PATH_LIST_BALANCES, request.clone()).await?;
            balances.extend(response.balances);
            if response.next_page_token.is_none() {
                break;
            }
            request.page_token = response.next_page_token;
        }

        Ok(balances)
    }

    pub async fn get_coin_metadata(&self, token_id: String) -> Result<GetCoinInfoResponse, Box<dyn Error + Send + Sync>> {
        let request = GetCoinInfoRequest { coin_type: Some(token_id) };
        self.grpc_unary("/sui.rpc.v2.StateService/GetCoinInfo", request).await
    }

    pub(crate) async fn list_coin_objects(&self, address: &str, coin_type: &str) -> Result<Vec<proto::Object>, Box<dyn Error + Send + Sync>> {
        let mut request = ListOwnedObjectsRequest {
            owner: Some(address.to_string()),
            page_size: Some(1000),
            object_type: Some(format!("0x2::coin::Coin<{}>", full_sui_coin_type(coin_type))),
            read_mask: Some(FieldMask::from_paths(["object_id", "version", "digest", "balance", "object_type"])),
            ..Default::default()
        };
        let mut objects = Vec::new();

        loop {
            let response: ListOwnedObjectsResponse = self.grpc_unary(PATH_LIST_OWNED_OBJECTS, request.clone()).await?;
            objects.extend(response.objects);
            if response.next_page_token.is_none() {
                break;
            }
            request.page_token = response.next_page_token;
        }

        Ok(objects)
    }

    pub async fn get_object(&self, object_id: String) -> Result<GetObjectResponse, Box<dyn Error + Send + Sync>> {
        let object_id = Address::from_str(&object_id)?;
        let request = GetObjectRequest::new(&object_id).with(|request| {
            request.read_mask = Some(FieldMask::from_paths(["object_id", "version", "digest"]));
        });
        self.grpc_unary(PATH_GET_OBJECT, request).await
    }

    pub async fn get_object_json<T>(&self, object_id: String) -> Result<T, Box<dyn Error + Send + Sync>>
    where
        T: DeserializeOwned,
    {
        let object_id = Address::from_str(&object_id)?;
        let request = GetObjectRequest::new(&object_id).with(|request| {
            request.read_mask = Some(FieldMask::from_paths(["json"]));
        });
        let response: GetObjectResponse = self.grpc_unary(PATH_GET_OBJECT, request).await?;
        let json = response.object.and_then(|object| object.json).ok_or("missing Sui object JSON")?;
        Ok(serde_json::from_value(json)?)
    }

    pub(crate) async fn get_function(&self, package_id: &str, module: &str, function: &str) -> Result<GetFunctionResponse, Box<dyn Error + Send + Sync>> {
        let package_id = Address::from_str(package_id)?;
        let request = GetFunctionRequest::new(&package_id, module, function);
        self.grpc_unary("/sui.rpc.v2.MovePackageService/GetFunction", request).await
    }

    pub async fn dry_run(&self, tx_data: String) -> Result<SimulateTransactionResponse, Box<dyn Error + Send + Sync>> {
        self.simulate_gas(decode_transaction_base64(&tx_data)?).await
    }

    pub(crate) async fn dry_run_without_gas_coins(&self, tx_data: &str) -> Result<SimulateTransactionResponse, Box<dyn Error + Send + Sync>> {
        let transaction: Transaction = bcs::from_bytes(&decode_base64(tx_data)?)?;
        let gas_payment = GasPayment {
            objects: Vec::new(),
            ..transaction.gas_payment
        };
        self.simulate_gas(GrpcTransaction::from_transaction_bcs(bcs::to_bytes(&Transaction { gas_payment, ..transaction })?)).await
    }

    async fn simulate_gas(&self, transaction: GrpcTransaction) -> Result<SimulateTransactionResponse, Box<dyn Error + Send + Sync>> {
        let request = SimulateTransactionRequest::new(transaction).with(|request| {
            request.read_mask = Some(FieldMask::from_paths(["transaction.effects.gas_used", "transaction.effects.status"]));
            request.checks = Some(TransactionChecks::Enabled);
        });
        self.grpc_unary(PATH_SIMULATE_TRANSACTION, request).await
    }

    pub async fn simulate_encoded_transaction(&self, encoded_transaction: &str) -> Result<SimulateTransactionResponse, Box<dyn Error + Send + Sync>> {
        let transaction = decode_transaction_base64(encoded_transaction)?;
        let request = SimulateTransactionRequest::new(transaction).with(|request| {
            request.read_mask = Some(FieldMask::from_paths(["transaction.balance_changes", "transaction.effects.status"]));
            request.checks = Some(TransactionChecks::Enabled);
        });
        self.grpc_unary(PATH_SIMULATE_TRANSACTION, request).await
    }

    pub async fn get_transaction(&self, transaction_id: String) -> Result<GetTransactionResponse, Box<dyn Error + Send + Sync>> {
        let request = GetTransactionRequest {
            digest: Some(transaction_id),
            read_mask: Some(FieldMask::from_paths(TRANSACTION_READ_MASK.iter().copied())),
        };
        self.grpc_unary("/sui.rpc.v2.LedgerService/GetTransaction", request).await
    }

    pub async fn get_checkpoint(&self, checkpoint: u64) -> Result<GetCheckpointResponse, Box<dyn Error + Send + Sync>> {
        let request = GetCheckpointRequest::by_sequence_number(checkpoint).with(|request| {
            request.read_mask = Some(FieldMask::from_paths(TRANSACTION_READ_MASK.iter().map(|path| format!("transactions.{path}"))));
        });
        self.grpc_unary("/sui.rpc.v2.LedgerService/GetCheckpoint", request).await
    }

    pub async fn broadcast(&self, data: String, signature: String) -> Result<ExecuteTransactionResponse, Box<dyn Error + Send + Sync>> {
        let transaction = decode_transaction_base64(&data)?;
        let signature = UserSignature::from_base64(&signature)?;
        let request = ExecuteTransactionRequest {
            transaction: Some(transaction),
            signatures: vec![GrpcUserSignature::from(&signature)],
            read_mask: Some(FieldMask::from_paths(["digest", "effects.status"])),
        };
        self.grpc_unary(PATH_EXECUTE_TRANSACTION, request).await
    }

    pub(crate) async fn get_address_signers(&self, address: &str) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
        let address = Address::from_str(address)?;
        let request = BatchGetObjectsRequest {
            requests: vec![GetObjectRequest::new(&AddressAliases::object_id(&address)?)],
            read_mask: Some(FieldMask::from_paths(["contents"])),
        };
        let response: proto::BatchGetObjectsResponse = self.grpc_unary(PATH_BATCH_GET_OBJECTS, request).await?;
        map_address_signers(&address, response)
    }

    pub(crate) async fn get_multiple_objects(&self, object_ids: Vec<String>) -> Result<Vec<proto::Object>, Box<dyn Error + Send + Sync>> {
        let requests = object_ids
            .into_iter()
            .map(|object_id| Ok(GetObjectRequest::new(&Address::from_str(&object_id)?)))
            .collect::<Result<Vec<_>, Box<dyn Error + Send + Sync>>>()?;
        let request = BatchGetObjectsRequest {
            requests,
            read_mask: Some(FieldMask::from_paths(["object_id", "version", "digest", "owner"])),
        };
        map_batch_objects(self.grpc_unary(PATH_BATCH_GET_OBJECTS, request).await?)
    }

    pub(crate) async fn get_service_info(&self) -> Result<GetServiceInfoResponse, Box<dyn Error + Send + Sync>> {
        self.grpc_unary("/sui.rpc.v2.LedgerService/GetServiceInfo", GetServiceInfoRequest).await
    }

    pub(crate) async fn get_epoch(&self, epoch: Option<u64>, read_mask: Option<FieldMask>) -> Result<GetEpochResponse, Box<dyn Error + Send + Sync>> {
        let request = GetEpochRequest { epoch, read_mask };
        self.grpc_unary(PATH_GET_EPOCH, request).await
    }
}

fn decode_transaction_base64(tx_data: &str) -> Result<GrpcTransaction, Box<dyn Error + Send + Sync>> {
    decode_transaction_bytes(&decode_base64(tx_data)?)
}

fn decode_transaction_bytes(tx_data: &[u8]) -> Result<GrpcTransaction, Box<dyn Error + Send + Sync>> {
    let _: Transaction = bcs::from_bytes(tx_data)?;
    Ok(GrpcTransaction::from_transaction_bcs(tx_data.to_vec()))
}

fn decode_inspect_transaction_bytes(sender: &str, tx_data: &[u8]) -> Result<GrpcTransaction, Box<dyn Error + Send + Sync>> {
    if let Ok(transaction) = decode_transaction_bytes(tx_data) {
        return Ok(transaction);
    }
    let kind: TransactionKind = bcs::from_bytes(tx_data)?;
    Ok(GrpcTransaction::from_kind(proto::TransactionKind::from(kind), sender))
}

fn full_sui_coin_type(coin_type: &str) -> String {
    match coin_type {
        SUI_COIN_TYPE => SUI_COIN_TYPE_FULL.to_string(),
        _ => coin_type.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tx_builder::decode_transaction;
    use primitives::hex;

    #[test]
    fn test_decode_inspect_transaction_bytes() {
        let (encoded, _) = include_str!("../../testdata/dapp_transactions.txt").lines().next().unwrap().split_once(' ').unwrap();
        let transaction: Transaction = decode_transaction(encoded).unwrap();
        let kind = bcs::to_bytes(&transaction.kind).unwrap();

        assert_eq!(
            hex::encode(decode_inspect_transaction_bytes("0x0", &kind).unwrap().encode()),
            include_str!("../../testdata/inspect_transaction_kind.hex").trim()
        );
        assert_eq!(
            hex::encode(decode_inspect_transaction_bytes("0x0", &decode_base64(encoded).unwrap()).unwrap().encode()),
            include_str!("../../testdata/inspect_transaction.hex").trim()
        );
        assert!(decode_inspect_transaction_bytes("0x0", &kind[1..]).is_err());
    }
}
