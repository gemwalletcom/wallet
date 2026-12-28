use model_derive::Model;
use num_bigint::BigUint;
use serde::{Deserialize, Serialize};
use serde_serializers::{deserialize_biguint_from_str, serialize_biguint};

use crate::{AssetId, NFTAssetId, PaymentLink, PaymentMerchant, PerpetualDirection, PerpetualProvider, SwapProvider, TransferDataOutputAction, stake_type::Resource, swap::SwapFailureReason};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionPaymentMetadata {
    pub link: PaymentLink,
    pub merchant: PaymentMerchant,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TransactionPerpetualMetadata {
    pub pnl: f64,
    pub price: f64,
    pub direction: PerpetualDirection,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_liquidation: Option<bool>,
    pub provider: Option<PerpetualProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referral_fee: Option<TransactionSwapReferralFee>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Hashable, Sendable")]
#[serde(rename_all = "camelCase")]
pub struct TransactionSwapMetadata {
    pub from_asset: AssetId,
    #[serde(serialize_with = "serialize_biguint", deserialize_with = "deserialize_biguint_from_str")]
    pub from_value: BigUint,
    pub to_asset: AssetId,
    #[serde(serialize_with = "serialize_biguint", deserialize_with = "deserialize_biguint_from_str")]
    pub to_value: BigUint,
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referral_fee: Option<TransactionSwapReferralFee>,
    #[model(skip)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<SwapFailureReason>,
    #[model(skip)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refund: Option<TransactionSwapRefund>,
}

impl TransactionSwapMetadata {
    pub fn new(from_asset: AssetId, from_value: BigUint, to_asset: AssetId, to_value: BigUint, provider: SwapProvider) -> Self {
        Self::from_provider_id(from_asset, from_value, to_asset, to_value, Some(provider.as_ref().to_string()))
    }

    pub fn swap_provider(&self) -> Option<SwapProvider> {
        self.provider.as_deref()?.parse().ok()
    }

    pub fn with_referral_fee(self, referral_fee: Option<TransactionSwapReferralFee>) -> Self {
        Self { referral_fee, ..self }
    }

    pub fn with_refund(self, refund: Option<TransactionSwapRefund>) -> Self {
        Self { refund, ..self }
    }

    pub fn from_provider_id(from_asset: AssetId, from_value: BigUint, to_asset: AssetId, to_value: BigUint, provider: Option<String>) -> Self {
        Self {
            from_asset,
            from_value,
            to_asset,
            to_value,
            provider,
            referral_fee: None,
            reason: None,
            refund: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionSwapRefund {
    pub asset_id: AssetId,
    #[serde(serialize_with = "serialize_biguint", deserialize_with = "deserialize_biguint_from_str")]
    pub value: BigUint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transaction_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Model)]
#[model(swift = "Equatable, Hashable, Sendable")]
#[serde(rename_all = "camelCase")]
pub struct TransactionSwapReferralFee {
    pub asset_id: AssetId,
    #[serde(serialize_with = "serialize_biguint", deserialize_with = "deserialize_biguint_from_str")]
    pub value: BigUint,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionNFTTransferMetadata {
    pub asset_id: NFTAssetId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl TransactionNFTTransferMetadata {
    pub fn new(asset_id: NFTAssetId, name: Option<String>) -> Self {
        Self { asset_id, name }
    }

    pub fn from_asset_id(asset_id: NFTAssetId) -> Self {
        Self { asset_id, name: None }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionResourceTypeMetadata {
    pub resource_type: Resource,
}

impl TransactionResourceTypeMetadata {
    pub fn new(resource_type: Resource) -> Self {
        Self { resource_type }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionSmartContractMetadata {
    pub method_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TransactionAssetTransfer {
    pub asset_id: AssetId,
    pub from: String,
    pub to: String,
    #[serde(deserialize_with = "deserialize_biguint_from_str", serialize_with = "serialize_biguint")]
    pub value: BigUint,
}

impl TransactionAssetTransfer {
    pub fn combine(transfers: impl IntoIterator<Item = Self>) -> Vec<Self> {
        transfers.into_iter().fold(Vec::new(), |mut asset_transfers: Vec<Self>, transfer| {
            match asset_transfers
                .iter_mut()
                .find(|existing| existing.asset_id == transfer.asset_id && existing.from == transfer.from && existing.to == transfer.to)
            {
                Some(existing) => existing.value += transfer.value,
                None => asset_transfers.push(transfer),
            }
            asset_transfers
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TransactionAssetTransfersMetadata {
    pub asset_transfers: Vec<TransactionAssetTransfer>,
}

impl TransactionAssetTransfersMetadata {
    pub fn first_with_metadata(asset_transfers: Vec<TransactionAssetTransfer>) -> Option<(TransactionAssetTransfer, Option<serde_json::Value>)> {
        let transfer = asset_transfers.first()?.clone();
        let metadata = (asset_transfers.len() > 1).then(|| serde_json::to_value(Self { asset_transfers }).ok()).flatten();
        Some((transfer, metadata))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_swap_provider() {
        let swap = |provider: Option<&str>| {
            TransactionSwapMetadata::from_provider_id(
                AssetId::from_chain(crate::Chain::Ethereum),
                BigUint::from(1u8),
                AssetId::from_chain(crate::Chain::Ethereum),
                BigUint::from(1u8),
                provider.map(str::to_string),
            )
        };

        assert_eq!(swap(Some("across")).swap_provider(), Some(SwapProvider::Across));
        assert_eq!(swap(Some("cetus_aggregator")).swap_provider(), Some(SwapProvider::CetusClmm));
        assert_eq!(swap(Some("not_a_provider")).swap_provider(), None);
        assert_eq!(swap(None).swap_provider(), None);
    }

    #[test]
    fn test_nft_transfer_metadata_serialization() {
        let asset_id = NFTAssetId::mock();
        let serialized = asset_id.to_string();
        assert_eq!(serde_json::to_value(TransactionNFTTransferMetadata::new(asset_id.clone(), None)).unwrap(), serde_json::json!({ "assetId": serialized }));
        assert_eq!(
            serde_json::to_value(TransactionNFTTransferMetadata::new(asset_id, Some("NFT".to_string()))).unwrap(),
            serde_json::json!({ "assetId": serialized, "name": "NFT" })
        );
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionWalletConnectMetadata {
    pub output_action: TransferDataOutputAction,
}
