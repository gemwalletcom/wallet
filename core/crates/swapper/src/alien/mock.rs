use async_trait::async_trait;
use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::sync::{Arc, Mutex};

use super::{AlienError, Target};
use gem_jsonrpc::RpcResponse;
use gem_jsonrpc::alien::RpcProvider;
use gem_jsonrpc::rpc::RpcProvider as GenericRpcProvider;
use primitives::Chain;
use serde_json::{Value, json};

pub type Posts = Arc<Mutex<Vec<usize>>>;

pub struct MockFn(pub Box<dyn Fn(Target) -> String + Send + Sync>);

impl fmt::Debug for MockFn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MockFn").finish()
    }
}

#[derive(Debug)]
pub struct ProviderMock {
    pub response: MockFn,
}

impl ProviderMock {
    pub fn new(string: String) -> Self {
        Self {
            response: MockFn(Box::new(move |_| string.clone())),
        }
    }

    pub fn mock_json_rpc_result(result: &str) -> Self {
        let result = result.to_string();
        mock_batch_provider(move |request| json!({"jsonrpc": "2.0", "id": request["id"], "result": result})).0
    }

    pub fn mock_tron_constant_result(result: &str) -> Self {
        Self::new(format!(r#"{{"constant_result":["{result:0>64}"]}}"#))
    }
}

#[async_trait]
impl GenericRpcProvider for ProviderMock {
    type Error = AlienError;

    async fn request(&self, target: Target) -> Result<RpcResponse, Self::Error> {
        Ok(RpcResponse {
            status: Some(200),
            headers: HashMap::new(),
            data: (self.response.0)(target).into_bytes(),
        })
    }
}

impl RpcProvider for ProviderMock {
    fn get_endpoint(&self, _chain: Chain) -> Result<String, AlienError> {
        Ok(String::from("http://localhost:8080"))
    }
}

pub fn mock_batch_provider(respond: impl Fn(&Value) -> Value + Send + Sync + 'static) -> (ProviderMock, Posts) {
    let posts = Posts::default();
    let recorded = posts.clone();
    let provider = ProviderMock {
        response: MockFn(Box::new(move |target| {
            let body = serde_json::from_slice::<Value>(&target.body.unwrap_or_default()).unwrap();
            let requests = body.as_array().cloned().unwrap_or_else(|| vec![body.clone()]);
            recorded.lock().unwrap().push(requests.len());
            let responses = requests.iter().map(&respond).collect::<Vec<_>>();
            if body.is_array() { json!(responses) } else { responses[0].clone() }.to_string()
        })),
    };
    (provider, posts)
}
