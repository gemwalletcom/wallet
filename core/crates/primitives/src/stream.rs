use serde::{Deserialize, Serialize};
use strum::IntoStaticStr;

use crate::response::ErrorDetail;
use crate::{AssetId, InAppNotification, SupportStreamEvent, TransactionId, TransactionsResponse, WalletId, WebSocketPricePayload};

pub const DEVICE_STREAM_CHANNEL_PREFIX: &str = "stream:device:";

pub fn device_stream_channel(device_id: &str) -> String {
    format!("{DEVICE_STREAM_CHANNEL_PREFIX}{device_id}")
}

#[derive(Debug, Clone, Serialize, Deserialize, IntoStaticStr)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
#[allow(clippy::large_enum_variant)]
pub enum StreamEvent {
    Prices(WebSocketPricePayload),
    Balances(StreamBalanceUpdate),
    Transactions(StreamTransactionsUpdate),
    PriceAlerts(StreamPriceAlertUpdate),
    Nft(StreamWalletUpdate),
    Perpetual(StreamWalletUpdate),
    InAppNotification(StreamNotificationUpdate),
    FiatTransaction(StreamWalletUpdate),
    WalletConfiguration(StreamWalletUpdate),
    Support(SupportStreamEvent),
    Error(ErrorDetail),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamMessagePrices {
    pub assets: Vec<AssetId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, IntoStaticStr)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
pub enum StreamMessage {
    GetPrices(StreamMessagePrices),
    SubscribePrices(StreamMessagePrices),
    UnsubscribePrices(StreamMessagePrices),
    AddPrices(StreamMessagePrices),
    SubscribeRealtimePrices(StreamMessagePrices),
    UnsubscribeRealtimePrices(StreamMessagePrices),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamBalanceUpdate {
    pub wallet_id: WalletId,
    pub asset_ids: Vec<AssetId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamTransactionsUpdate {
    pub wallet_id: WalletId,
    pub transactions: Vec<TransactionId>,
    pub asset_ids: Vec<AssetId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<TransactionsResponse>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamPriceAlertUpdate {
    pub assets: Vec<AssetId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamWalletUpdate {
    pub wallet_id: WalletId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamNotificationUpdate {
    pub wallet_id: WalletId,
    pub notification: InAppNotification,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Chain, Transaction};

    #[test]
    fn test_balance_update_requires_asset_ids_not_legacy_asset_id() {
        for payload in [
            r#"{"walletId":"multicoin_0x1","assetIds":["ethereum","solana"]}"#,
            r#"{"walletId":"multicoin_0x1","assetId":"ethereum","assetIds":["ethereum","solana"]}"#,
        ] {
            let update: StreamBalanceUpdate = serde_json::from_str(payload).unwrap();

            assert_eq!(update.wallet_id, WalletId::Multicoin("0x1".into()));
            assert_eq!(update.asset_ids, vec![AssetId::from_chain(Chain::Ethereum), AssetId::from_chain(Chain::Solana)]);
        }

        let legacy_only = r#"{"walletId":"multicoin_0x1","assetId":"ethereum"}"#;
        assert!(serde_json::from_str::<StreamBalanceUpdate>(legacy_only).is_err());
    }

    #[test]
    fn test_stream_event_error() {
        let event = StreamEvent::Error(ErrorDetail {
            message: "unknown variant `dash`".to_string(),
            data: None,
        });

        assert_eq!(serde_json::to_string(&event).unwrap(), r#"{"event":"error","data":{"message":"unknown variant `dash`"}}"#);
    }

    #[test]
    fn test_transactions_update_details_are_optional() {
        let ids_only = StreamTransactionsUpdate::mock("0x1", Chain::Ethereum, "0x2");
        let json = r#"{"walletId":"multicoin_0x1","transactions":["ethereum_0x2"],"assetIds":["ethereum"]}"#;

        assert_eq!(serde_json::to_string(&ids_only).unwrap(), json);
        assert_eq!(serde_json::from_str::<StreamTransactionsUpdate>(json).unwrap(), ids_only);

        let detailed = StreamTransactionsUpdate {
            details: Some(TransactionsResponse::new(vec![Transaction::mock()], vec![])),
            ..ids_only
        };
        assert_eq!(serde_json::from_value::<StreamTransactionsUpdate>(serde_json::to_value(&detailed).unwrap()).unwrap(), detailed);
    }

    #[test]
    fn test_wallet_configuration_event() {
        let event = StreamEvent::WalletConfiguration(StreamWalletUpdate {
            wallet_id: WalletId::Multicoin("0x1".into()),
        });

        assert_eq!(serde_json::to_string(&event).unwrap(), r#"{"event":"walletConfiguration","data":{"walletId":"multicoin_0x1"}}"#);
    }
}
