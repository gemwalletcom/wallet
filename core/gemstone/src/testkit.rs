use crate::alien::{AlienError, AlienHttpMethod, AlienProvider, AlienResponse, AlienTarget};
use crate::models::transaction::GemSignedTransaction;
use crate::payment::GemPaymentService;
use crate::services::assets::GemAssetsService;
use crate::services::balance::testkit::{BalanceTestkit, MemoryBalanceStore};
use crate::services::error::GemServiceError;
use crate::services::preferences::{GemPreferencesStore, GemSecureStore};
use async_trait::async_trait;
use gem_client::testkit::MockClient;
use gem_client::{CONTENT_TYPE, Client, ContentType};
use gem_wallet_connect::WCEthereumTransaction;
use num_bigint::BigUint;
use payment::PaymentTransaction;
use primitives::testkit::signer_mock::{TEST_EVM_RECIPIENT, TEST_EVM_SENDER};
use primitives::{Chain, ChainAddress, PaymentInvoice, TransactionType, TransferDataOutputType};
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

#[derive(Debug)]
pub struct TestAlienProvider {
    response: Arc<AlienResponse>,
    by_path: Vec<(String, Arc<AlienResponse>)>,
    by_request_type: Vec<(String, Arc<AlienResponse>)>,
    requested: Mutex<Vec<String>>,
    requested_types: Mutex<Vec<String>>,
    requested_bodies: Mutex<Vec<Vec<u8>>>,
    signed_wallet_ids: Mutex<Vec<String>>,
    error: Option<AlienError>,
    jsonrpc: Option<MockClient>,
    pub yields_while_requesting: AtomicBool,
    pub held_path: Mutex<Option<String>>,
}

impl TestAlienProvider {
    pub fn new(response: AlienResponse) -> Self {
        Self {
            response: Arc::new(response),
            by_path: Vec::new(),
            by_request_type: Vec::new(),
            requested: Mutex::new(Vec::new()),
            requested_types: Mutex::new(Vec::new()),
            requested_bodies: Mutex::new(Vec::new()),
            signed_wallet_ids: Mutex::new(Vec::new()),
            error: None,
            jsonrpc: None,
            yields_while_requesting: AtomicBool::new(false),
            held_path: Mutex::new(None),
        }
    }

    pub fn offline() -> Self {
        Self {
            error: Some(AlienError::Offline),
            ..Self::with_status(200)
        }
    }

    pub fn with_json_by_path(status: u16, bodies: &[(&str, &str)]) -> Self {
        Self {
            by_path: bodies
                .iter()
                .map(|(path, body)| ((*path).to_string(), Arc::new(AlienResponse::new(Some(status), HashMap::new(), body.as_bytes().to_vec()))))
                .collect(),
            ..Self::with_json(status, "[]")
        }
    }

    pub fn with_json_by_request_type(bodies: &[(&str, &str)]) -> Self {
        Self {
            by_request_type: bodies
                .iter()
                .map(|(kind, body)| ((*kind).to_string(), Arc::new(AlienResponse::new(Some(200), HashMap::new(), body.as_bytes().to_vec()))))
                .collect(),
            ..Self::with_status(404)
        }
    }

    pub fn with_jsonrpc(node: MockClient) -> Self {
        Self {
            jsonrpc: Some(node),
            ..Self::with_status(200)
        }
    }

    pub fn with_status(status: u16) -> Self {
        Self::new(AlienResponse::new(Some(status), HashMap::new(), Vec::new()))
    }

    pub fn with_json(status: u16, body: &str) -> Self {
        Self::new(AlienResponse::new(Some(status), HashMap::new(), body.as_bytes().to_vec()))
    }

    pub fn requested_paths(&self) -> Vec<String> {
        self.requested.lock().unwrap().clone()
    }

    pub fn requested_types(&self) -> Vec<String> {
        self.requested_types.lock().unwrap().clone()
    }

    pub fn requested_bodies(&self) -> Vec<Vec<u8>> {
        self.requested_bodies.lock().unwrap().clone()
    }

    pub fn signed_wallet_ids(&self) -> Vec<String> {
        self.signed_wallet_ids.lock().unwrap().clone()
    }
}

#[async_trait]
impl AlienProvider for TestAlienProvider {
    async fn request(&self, target: AlienTarget) -> Result<Arc<AlienResponse>, AlienError> {
        let path = target.url.find("/v").map(|index| target.url[index..].to_string()).unwrap_or(target.url);
        self.requested.lock().unwrap().push(path.clone());
        self.requested_bodies.lock().unwrap().extend(target.body.clone());
        if let Some(signature) = target.headers.as_ref().and_then(|headers| gem_auth::DeviceSignature::from_fields(|name| headers.get(name).map(String::as_str))) {
            self.signed_wallet_ids.lock().unwrap().push(signature.wallet_id.unwrap_or_default());
        }
        if self.yields_while_requesting.load(Ordering::SeqCst) {
            YieldOnce::default().await;
        }
        while self.held_path.lock().unwrap().as_deref().is_some_and(|held| path.contains(held)) {
            YieldOnce::default().await;
        }
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        if let Some(node) = &self.jsonrpc {
            let body: Value = serde_json::from_slice(target.body.as_deref().unwrap_or_default()).unwrap_or_default();
            let answer: Value = node.post_with(&path, &body, HashMap::new()).await.map_err(|error| AlienError::ResponseError { msg: error.to_string() })?;
            return Ok(Arc::new(AlienResponse::new(Some(200), HashMap::new(), serde_json::to_vec(&answer).unwrap())));
        }
        if !self.by_request_type.is_empty() {
            let body: Value = serde_json::from_slice(target.body.as_deref().unwrap()).unwrap();
            let kind = body["type"].as_str();
            let dex_kind = kind.zip(body["dex"].as_str()).map(|(kind, dex)| format!("{kind}:{dex}"));
            self.requested_types.lock().unwrap().extend(kind.map(str::to_string));
            let response = |key: Option<&str>| self.by_request_type.iter().find(|(kind, _)| key == Some(kind.as_str())).map(|(_, response)| response.clone());
            return Ok(response(dex_kind.as_deref()).or_else(|| response(kind)).unwrap_or_else(|| self.response.clone()));
        }
        let matched = self.by_path.iter().find(|(fragment, _)| path.contains(fragment.as_str()));
        Ok(matched.map(|(_, response)| response.clone()).unwrap_or_else(|| self.response.clone()))
    }
}

pub fn mock_alien_target(request_type: &str) -> AlienTarget {
    AlienTarget {
        url: "https://example.com/info".to_string(),
        method: AlienHttpMethod::Post,
        headers: Some(HashMap::from([(CONTENT_TYPE.to_string(), ContentType::ApplicationJson.as_ref().to_string())])),
        body: Some(serde_json::to_vec(&serde_json::json!({ "type": request_type })).unwrap()),
    }
}

pub fn mock_wc_ethereum_transaction() -> WCEthereumTransaction {
    WCEthereumTransaction {
        chain_id: None,
        from: TEST_EVM_SENDER.to_string(),
        to: TEST_EVM_RECIPIENT.to_string(),
        value: Some(BigUint::from(10_000_000_000_000_000u64)),
        gas: None,
        gas_limit: None,
        gas_price: None,
        max_fee_per_gas: None,
        max_priority_fee_per_gas: None,
        nonce: None,
        data: None,
    }
}

impl GemPaymentService {
    pub fn mock() -> Self {
        let provider: Arc<dyn AlienProvider> = Arc::new(TestAlienProvider::with_status(200));
        let balance = BalanceTestkit::new(MemoryBalanceStore::default());
        Self::new(provider.clone(), Arc::new(GemAssetsService::mock(provider, balance.assets)), Arc::new(balance.service))
    }
}

pub fn mock_payment_transaction() -> PaymentTransaction {
    PaymentTransaction {
        invoice: PaymentInvoice::mock(),
        account: ChainAddress::new(Chain::Solana, "HA4hQMs22nCuRN7iLDBsBkboz2SnLM1WkNtzLo6xEDY5".to_string()),
        transaction: "encoded".to_string(),
        transaction_type: TransactionType::Transfer,
        memo: None,
        request: None,
        output_type: TransferDataOutputType::EncodedTransaction,
        approval: None,
    }
}

impl GemSignedTransaction {
    pub fn mock(transaction_type: TransactionType) -> Self {
        Self {
            data: "signed".to_string(),
            transaction_type,
            sequence: None,
        }
    }
}

#[derive(Debug, Default)]
pub struct EmptyPreferences;

impl GemSecureStore for EmptyPreferences {
    fn get(&self, _key: String) -> Result<Option<String>, GemServiceError> {
        Ok(None)
    }

    fn set(&self, _key: String, _value: String) -> Result<(), GemServiceError> {
        Ok(())
    }

    fn remove(&self, _key: String) -> Result<(), GemServiceError> {
        Ok(())
    }
}

impl GemPreferencesStore for EmptyPreferences {
    fn get(&self, _key: String) -> Option<String> {
        None
    }

    fn set(&self, _key: String, _value: String) -> Result<(), GemServiceError> {
        Ok(())
    }

    fn remove(&self, _key: String) -> Result<(), GemServiceError> {
        Ok(())
    }

    fn clear(&self) -> Result<(), GemServiceError> {
        Ok(())
    }
}

#[derive(Default)]
pub struct YieldOnce {
    yielded: bool,
}

impl Future for YieldOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            return Poll::Ready(());
        }
        self.yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    }
}
