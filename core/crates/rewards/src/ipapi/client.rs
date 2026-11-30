use std::error::Error;

use async_trait::async_trait;
use gem_client::ClientExt;
use gem_reqwest::ReqwestClient;
use primitives::IpCheckResult;

use super::model::{IpApiRequest, IpApiResponse};
use super::target::IpApiTarget;
use crate::ip_check_provider::IpCheckProvider;

#[derive(Clone)]
pub struct IpApiClient {
    client: ReqwestClient,
    api_key: String,
}

impl IpApiClient {
    pub fn new(url: String, api_key: String) -> Self {
        Self {
            client: ReqwestClient::new(url, gem_reqwest::reqwest_client()),
            api_key,
        }
    }
}

#[async_trait]
impl IpCheckProvider for IpApiClient {
    fn name(&self) -> &'static str {
        "ipapi"
    }

    async fn check_ip(&self, ip_address: &str) -> Result<IpCheckResult, Box<dyn Error + Send + Sync>> {
        let request = IpApiRequest {
            q: ip_address.to_string(),
            key: self.api_key.clone(),
        };
        let response: IpApiResponse = self.client.post(IpApiTarget::Check, &request).await?;

        Ok(response.as_ip_check_result())
    }
}
