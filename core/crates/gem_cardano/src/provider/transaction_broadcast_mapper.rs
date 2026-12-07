use std::error::Error;

use primitives::graphql::GraphqlData;

use crate::models::transaction::TransactionBroadcast;

pub(crate) fn map_transaction_broadcast(response: Option<TransactionBroadcast>) -> Result<String, Box<dyn Error + Sync + Send>> {
    let hash = response.and_then(|data| data.submit_transaction).map(|submit_transaction| submit_transaction.hash).ok_or("Failed to broadcast transaction")?;
    if hash.is_empty() { Err("Empty transaction hash".into()) } else { Ok(hash) }
}

pub fn map_transaction_broadcast_response_from_str(response: &str) -> Result<String, Box<dyn Error + Sync + Send>> {
    map_transaction_broadcast(serde_json::from_slice::<GraphqlData<TransactionBroadcast>>(response.as_bytes())?.into_data()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_transaction_broadcast() {
        let submitted: TransactionBroadcast = serde_json::from_str(r#"{"submitTransaction":{"hash":"tx_hash"}}"#).unwrap();
        let unhashed: TransactionBroadcast = serde_json::from_str(r#"{"submitTransaction":{"hash":""}}"#).unwrap();
        let empty: TransactionBroadcast = serde_json::from_str(r#"{"submitTransaction":null}"#).unwrap();

        assert_eq!(map_transaction_broadcast(Some(submitted)).unwrap(), "tx_hash");
        assert_eq!(map_transaction_broadcast(Some(unhashed)).unwrap_err().to_string(), "Empty transaction hash");
        assert_eq!(map_transaction_broadcast(Some(empty)).unwrap_err().to_string(), "Failed to broadcast transaction");
        assert_eq!(map_transaction_broadcast(None).unwrap_err().to_string(), "Failed to broadcast transaction");
    }
}
