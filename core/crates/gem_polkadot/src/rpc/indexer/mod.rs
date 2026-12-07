use std::error::Error;

use gem_client::{Client, ClientExt};
use serde::Serialize;

use crate::models::SubscanResponse;
use crate::rpc::target::SubscanTarget;

const NATIVE_ASSET: &str = "DOT";
const MAX_TRANSFERS_LIMIT: usize = 25;

#[derive(Debug, Serialize)]
struct TransfersRequest<'a> {
    address: &'a str,
    asset_unique_id: &'static str,
    direction: &'static str,
    order: &'static str,
    page: usize,
    row: usize,
}

#[derive(Clone, Debug)]
pub struct PolkadotIndexer<C: Client> {
    client: C,
}

impl<C: Client> PolkadotIndexer<C> {
    pub fn new(client: C) -> Self {
        Self { client }
    }

    pub async fn get_transfers(&self, address: &str, limit: usize) -> Result<SubscanResponse, Box<dyn Error + Send + Sync>> {
        let request = TransfersRequest {
            address,
            asset_unique_id: NATIVE_ASSET,
            direction: "all",
            order: "desc",
            page: 0,
            row: limit.min(MAX_TRANSFERS_LIMIT),
        };
        Ok(self.client.post(SubscanTarget::Transfers, &request).await?)
    }
}

#[cfg(test)]
mod tests {
    use gem_client::testkit::MockClient;
    use serde_json::Value;

    use super::*;

    #[tokio::test]
    async fn test_get_transfers() {
        let client = MockClient::new().with_post(move |path, body| {
            assert_eq!(path, "/api/v2/scan/transfers");
            let request: Value = serde_json::from_slice(body).unwrap();
            let expected_request: Value = serde_json::from_str(include_str!("../../../testdata/subscan_transfers_request.json")).unwrap();
            assert_eq!(request, expected_request);
            Ok(include_str!("../../../testdata/subscan_asset_hub_transfers.json").as_bytes().to_vec())
        });

        PolkadotIndexer::new(client).get_transfers("address", 100).await.unwrap();
    }
}
