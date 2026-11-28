mod mapper;

use std::error::Error;

use gem_client::{Client, ClientExt};
use num_bigint::BigUint;
use number_formatter::BigNumberFormatter;
use primitives::Transaction;
use serde::{Deserialize, Serialize, de};
use serde_serializers::deserialize_biguint_from_str;

use self::mapper::map_transaction;
use crate::rpc::target::SubscanTarget;

const NATIVE_ASSET: &str = "DOT";
const MAX_TRANSFERS_LIMIT: usize = 25;
const POLKADOT_DECIMALS: u32 = 10;

fn deserialize_dot_amount<'de, D>(deserializer: D) -> Result<BigUint, D::Error>
where
    D: de::Deserializer<'de>,
{
    let amount = String::deserialize(deserializer)?;
    BigNumberFormatter::value_from_amount_biguint(&amount, POLKADOT_DECIMALS).map_err(de::Error::custom)
}

#[derive(Debug, Serialize)]
struct TransfersRequest<'a> {
    address: &'a str,
    asset_unique_id: &'static str,
    direction: &'static str,
    order: &'static str,
    page: usize,
    row: usize,
}

#[derive(Debug, Deserialize)]
struct SubscanResponse {
    data: TransfersData,
}

#[derive(Debug, Deserialize)]
struct TransfersData {
    transfers: Option<Vec<SubscanTransfer>>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SubscanTransfer {
    #[serde(deserialize_with = "deserialize_dot_amount")]
    pub amount: BigUint,
    pub block_timestamp: i64,
    #[serde(deserialize_with = "deserialize_biguint_from_str")]
    pub fee: BigUint,
    pub from: String,
    pub hash: String,
    pub success: bool,
    pub to: String,
}

#[derive(Clone, Debug)]
pub struct PolkadotIndexer<C: Client> {
    client: C,
}

impl<C: Client> PolkadotIndexer<C> {
    pub fn new(client: C) -> Self {
        Self { client }
    }

    async fn get_transfers(&self, address: &str, limit: usize, from_timestamp: Option<u64>) -> Result<Vec<SubscanTransfer>, Box<dyn Error + Send + Sync>> {
        let from_timestamp = from_timestamp.map(i64::try_from).transpose()?;
        let request = TransfersRequest {
            address,
            asset_unique_id: NATIVE_ASSET,
            direction: "all",
            order: "desc",
            page: 0,
            row: limit.min(MAX_TRANSFERS_LIMIT),
        };
        let response: SubscanResponse = self.client.post(SubscanTarget::Transfers, &request).await?;
        Ok(response
            .data
            .transfers
            .unwrap_or_default()
            .into_iter()
            .filter(|transfer| from_timestamp.is_none_or(|timestamp| transfer.block_timestamp >= timestamp))
            .collect())
    }

    pub(crate) async fn get_transactions_by_address(&self, address: &str, limit: usize, from_timestamp: Option<u64>) -> Result<Vec<Transaction>, Box<dyn Error + Send + Sync>> {
        self.get_transfers(address, limit, from_timestamp).await?.chunk_by(|first, second| first.hash == second.hash).map(map_transaction).collect()
    }
}

#[cfg(test)]
mod tests {
    use gem_client::testkit::MockClient;
    use primitives::TransactionDirection;
    use serde_json::Value;

    use super::*;

    #[tokio::test]
    async fn test_get_transactions_by_address() {
        let client = MockClient::new().with_post(move |path, body| {
            assert_eq!(path, "/api/v2/scan/transfers");
            let request: Value = serde_json::from_slice(body).unwrap();
            let expected_request: Value = serde_json::from_str(include_str!("../../../testdata/subscan_transfers_request.json")).unwrap();
            assert_eq!(request, expected_request);
            Ok(include_str!("../../../testdata/subscan_asset_hub_transfers.json").as_bytes().to_vec())
        });

        let transactions = PolkadotIndexer::new(client).get_transactions_by_address("address", 100, None).await.unwrap();

        assert_eq!(
            transactions.iter().map(Transaction::hash).collect::<Vec<_>>(),
            vec![
                "0x5ed3e43d73162091d95cdc622924199241fc04b2d78fb493873b8d59dc6cede6",
                "0x4207d705d9b65f7d1eadb5d5ed0318469376eb9fb0298cf526003310decf56cf",
                "0x7377d134e6ca0f464870e0a87e5b71e7ce5b8413b835fa735f855ea0d6b03c4a"
            ]
        );
        assert_eq!(transactions.iter().map(|transaction| transaction.value.to_string()).collect::<Vec<_>>(), vec!["410004743", "18477636728", "29000000000"]);
        assert_eq!(transactions.iter().map(|transaction| transaction.fee.to_string()).collect::<Vec<_>>(), vec!["8670082", "8920082", "8958355"]);
        assert_eq!(transactions.iter().map(|transaction| transaction.metadata.clone()).collect::<Vec<_>>(), vec![None, None, None]);

        let batch_client = MockClient::new().with_post(|path, _| {
            assert_eq!(path, "/api/v2/scan/transfers");
            Ok(include_str!("../../../testdata/subscan_asset_hub_batch_transfers.json").as_bytes().to_vec())
        });
        let recipients = [
            ("16Pz3rHUJDomUn4MfJvd3xoqqgUS4ZpVurwhXtSD4ESUWq4c", 2_056_141_300_000u64),
            ("13b1egByyUZtUqn3ZVKRqLPvjXeg1UUc2eVNdSzP5peoCvRf", 7_980_766_240_700),
            ("16aV4vpCyu2jER4b9LnBtYMqocv9UGpmE5y4yyvVsWs4g3yo", 630_219_983_900),
        ];

        let batch = PolkadotIndexer::new(batch_client).get_transactions_by_address("address", 100, None).await.unwrap();

        assert_eq!(
            batch.iter().map(|transaction| (transaction.hash(), transaction.to.as_str(), transaction.value.clone())).collect::<Vec<_>>(),
            vec![("0x5fbda6be5df8b64d61e17b377ce543601e1f713efea6ba1223c599317fd888d7", recipients[0].0, BigUint::from(recipients[0].1))]
        );
        for (to, value) in recipients {
            let wallet = batch[0].finalize(vec![to.to_string()]);
            assert_eq!((wallet.to.as_str(), wallet.value, wallet.direction, wallet.metadata), (to, BigUint::from(value), TransactionDirection::Incoming, None));
        }

        let empty_client = MockClient::new().with_post(|path, _| {
            assert_eq!(path, "/api/v2/scan/transfers");
            Ok(include_str!("../../../testdata/subscan_empty_transfers.json").as_bytes().to_vec())
        });

        let empty_transactions = PolkadotIndexer::new(empty_client).get_transactions_by_address("address", 100, None).await.unwrap();

        assert_eq!(empty_transactions.len(), 0);
    }
}
