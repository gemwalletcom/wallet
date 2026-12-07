use std::error::Error;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphqlData<T> {
    pub data: Option<T>,
    pub errors: Option<Vec<GraphqlError>>,
}

impl<T> GraphqlData<T> {
    pub fn into_data(self) -> Result<Option<T>, Box<dyn Error + Send + Sync>> {
        match self.errors.and_then(|errors| errors.into_iter().next()) {
            Some(error) => Err(error.message.into()),
            None => Ok(self.data),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphqlError {
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_into_data() {
        let data: GraphqlData<u64> = serde_json::from_str(r#"{"data":1}"#).unwrap();
        let empty: GraphqlData<u64> = serde_json::from_str(r#"{"data":null}"#).unwrap();
        let failed: GraphqlData<u64> = serde_json::from_str(r#"{"data":1,"errors":[{"message":"BadInputsUTxO"},{"message":"second"}]}"#).unwrap();

        assert_eq!(data.into_data().unwrap(), Some(1));
        assert_eq!(empty.into_data().unwrap(), None);
        assert_eq!(failed.into_data().unwrap_err().to_string(), "BadInputsUTxO");
    }
}
