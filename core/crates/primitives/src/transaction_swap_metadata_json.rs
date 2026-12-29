use num_bigint::BigUint;
use serde::{Deserialize, Serialize};
use serde_serializers::{deserialize_option_biguint_from_str, serialize_option_biguint};

use crate::{AssetId, TransactionAssetValue, TransactionSwapMetadata, swap::SwapFailureReason};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TransactionSwapMetadataJson {
    from: Option<TransactionAssetValue>,
    to: Option<TransactionAssetValue>,
    from_asset: Option<AssetId>,
    #[serde(default, serialize_with = "serialize_option_biguint", deserialize_with = "deserialize_option_biguint_from_str")]
    from_value: Option<BigUint>,
    to_asset: Option<AssetId>,
    #[serde(default, serialize_with = "serialize_option_biguint", deserialize_with = "deserialize_option_biguint_from_str")]
    to_value: Option<BigUint>,
    provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    referral_fee: Option<TransactionAssetValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<SwapFailureReason>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refund: Option<TransactionAssetValue>,
}

impl From<TransactionSwapMetadata> for TransactionSwapMetadataJson {
    fn from(metadata: TransactionSwapMetadata) -> Self {
        Self {
            from_asset: Some(metadata.from.asset_id.clone()),
            from_value: Some(metadata.from.value.clone()),
            to_asset: Some(metadata.to.asset_id.clone()),
            to_value: Some(metadata.to.value.clone()),
            from: Some(metadata.from),
            to: Some(metadata.to),
            provider: metadata.provider,
            referral_fee: metadata.referral_fee,
            reason: metadata.reason,
            refund: metadata.refund,
        }
    }
}

impl TryFrom<TransactionSwapMetadataJson> for TransactionSwapMetadata {
    type Error = &'static str;

    fn try_from(json: TransactionSwapMetadataJson) -> Result<Self, Self::Error> {
        let asset_value = |current: Option<TransactionAssetValue>, asset_id: Option<AssetId>, value: Option<BigUint>| current.or_else(|| Some(TransactionAssetValue::new(asset_id?, value?)));
        Ok(Self {
            from: asset_value(json.from, json.from_asset, json.from_value).ok_or("missing from")?,
            to: asset_value(json.to, json.to_asset, json.to_value).ok_or("missing to")?,
            provider: json.provider,
            referral_fee: json.referral_fee,
            reason: json.reason,
            refund: json.refund,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Chain;
    use serde_json::json;

    #[test]
    fn test_swap_metadata_reads_both_shapes() {
        let metadata = TransactionSwapMetadata::from_provider_id(AssetId::from_chain(Chain::Ethereum), 1u32.into(), AssetId::from_chain(Chain::Bitcoin), 2u32.into(), Some("relay".to_string()));
        let current = json!({ "from": { "assetId": "ethereum", "value": "1" }, "to": { "assetId": "bitcoin", "value": "2" }, "provider": "relay" });
        let previous = json!({ "fromAsset": "ethereum", "fromValue": "1", "toAsset": "bitcoin", "toValue": "2", "provider": "relay" });

        for json in [current, previous] {
            assert_eq!(serde_json::from_value::<TransactionSwapMetadata>(json).unwrap(), metadata);
        }
        assert!(serde_json::from_value::<TransactionSwapMetadata>(json!({ "fromAsset": "ethereum", "fromValue": "1" })).is_err());
    }

    #[test]
    fn test_swap_metadata_writes_both_shapes() {
        let refund = TransactionAssetValue::new(AssetId::from_chain(Chain::Base), 3u32.into());
        let metadata = TransactionSwapMetadata::from_provider_id(AssetId::from_chain(Chain::Ethereum), 1u32.into(), AssetId::from_chain(Chain::Bitcoin), 2u32.into(), None).with_refund(Some(refund));

        assert_eq!(
            serde_json::to_value(metadata).unwrap(),
            json!({
                "from": { "assetId": "ethereum", "value": "1" },
                "to": { "assetId": "bitcoin", "value": "2" },
                "fromAsset": "ethereum",
                "fromValue": "1",
                "toAsset": "bitcoin",
                "toValue": "2",
                "provider": null,
                "refund": { "assetId": "base", "value": "3" },
            })
        );
    }
}
