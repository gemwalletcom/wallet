use primitives::{AssetId, Chain, ChainAddress, FiatProviderName, FiatWebhook, ListId, NFTAssetId, NotificationType, PriceData, PriceId, Transaction, TransactionId, TransactionIdRequest};
use push_notification::{FailedNotification, GorushNotification};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransactionNotificationType {
    NewTransaction,
    StateChange,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionsPayload {
    pub chain: Chain,
    pub blocks: Vec<u64>,
    pub transactions: Vec<Transaction>,
    #[serde(default)]
    pub notify_devices: bool,
    pub notification_type: TransactionNotificationType,
}

impl fmt::Display for TransactionsPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "chain={}, blocks={:?}, transactions={}", self.chain.as_ref(), self.blocks, self.transactions.len())
    }
}

impl TransactionsPayload {
    pub fn new(chain: Chain, transactions: Vec<Transaction>) -> Self {
        Self {
            chain,
            blocks: vec![],
            transactions,
            notify_devices: false,
            notification_type: TransactionNotificationType::NewTransaction,
        }
    }

    pub fn new_with_notify(chain: Chain, blocks: Vec<u64>, transactions: Vec<Transaction>) -> Self {
        Self {
            chain,
            blocks,
            transactions,
            notify_devices: true,
            notification_type: TransactionNotificationType::NewTransaction,
        }
    }

    pub fn new_state_change_with_notify(chain: Chain, transactions: Vec<Transaction>) -> Self {
        Self {
            chain,
            blocks: vec![],
            transactions,
            notify_devices: true,
            notification_type: TransactionNotificationType::StateChange,
        }
    }

    pub fn batches(mut self, max_bytes: usize) -> Result<Vec<Self>, serde_json::Error> {
        let mut batches: Vec<Vec<Transaction>> = vec![];
        let mut batch_bytes = 0;
        for transaction in std::mem::take(&mut self.transactions) {
            let bytes = serde_json::to_vec(&transaction)?.len();
            match batches.last_mut() {
                Some(batch) if batch_bytes + bytes <= max_bytes => {
                    batch_bytes += bytes;
                    batch.push(transaction);
                }
                _ => {
                    batch_bytes = bytes;
                    batches.push(vec![transaction]);
                }
            }
        }
        Ok(batches.into_iter().map(|transactions| Self { transactions, ..self.clone() }).collect())
    }

    pub fn should_notify_devices(&self) -> bool {
        self.notify_devices
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationsPayload {
    pub notifications: Vec<GorushNotification>,
}

impl fmt::Display for NotificationsPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "notifications={}", self.notifications.len())
    }
}

impl NotificationsPayload {
    pub fn new(notifications: Vec<GorushNotification>) -> Self {
        Self { notifications }
    }

    pub fn batches(notifications: Vec<GorushNotification>, size: usize) -> Vec<Self> {
        notifications.chunks(size).map(|chunk| Self::new(chunk.to_vec())).collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationsFailedPayload {
    pub failures: Vec<FailedNotification>,
}

impl fmt::Display for NotificationsFailedPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "failures={}", self.failures.len())
    }
}

impl NotificationsFailedPayload {
    pub fn new(failures: Vec<FailedNotification>) -> Self {
        Self { failures }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchAssetsPayload {
    pub asset_id: AssetId,
}

impl fmt::Display for FetchAssetsPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "chain={}, asset_id={}", self.asset_id.chain.as_ref(), self.asset_id)
    }
}

impl FetchAssetsPayload {
    pub fn new(asset_id: AssetId) -> Self {
        Self { asset_id }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchAssetAssociationsPayload {
    pub id: String,
    pub price_id: PriceId,
}

impl fmt::Display for FetchAssetAssociationsPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "id={}, price_id={}", self.id, self.price_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FetchPricesPayload {
    AssetId(AssetId),
    PriceId(PriceId),
}

impl fmt::Display for FetchPricesPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AssetId(v) => v.fmt(f),
            Self::PriceId(v) => v.fmt(f),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchListPayload {
    pub id: String,
    pub list_id: ListId,
}

impl fmt::Display for FetchListPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "id={}, list_id={}", self.id, self.list_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchBlocksPayload {
    pub chain: Chain,
    pub block: u64,
}

impl fmt::Display for FetchBlocksPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "chain={}, block={}", self.chain.as_ref(), self.block)
    }
}

impl FetchBlocksPayload {
    pub fn new(chain: Chain, block: u64) -> Self {
        Self { chain, block }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FetchTransactionsPayload {
    Transaction(TransactionIdRequest),
    Transactions(Vec<TransactionIdRequest>),
}

impl fmt::Display for FetchTransactionsPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(request) => write!(f, "{request}"),
            Self::Transactions(requests) => write!(f, "transactions={}", requests.len()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchNFTAssetPayload {
    pub asset_id: NFTAssetId,
}

impl FetchNFTAssetPayload {
    pub fn new(asset_id: NFTAssetId) -> Self {
        Self { asset_id }
    }
}

impl fmt::Display for FetchNFTAssetPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "chain={}, asset_id={}", self.asset_id.chain.as_ref(), self.asset_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainAddressPayload {
    pub value: ChainAddress,
}

impl ChainAddressPayload {
    pub fn new(value: ChainAddress) -> Self {
        Self { value }
    }
}

impl fmt::Display for ChainAddressPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "chain={}, address={}", self.value.chain, self.value.address)
    }
}

impl From<ChainAddress> for ChainAddressPayload {
    fn from(chain_address: ChainAddress) -> Self {
        Self::new(chain_address)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FiatWebhookPayload {
    pub provider: FiatProviderName,
    pub data: serde_json::Value,
    pub payload: FiatWebhook,
}

impl FiatWebhookPayload {
    pub fn new(provider: FiatProviderName, data: serde_json::Value, payload: FiatWebhook) -> Self {
        Self { provider, data, payload }
    }
}

impl fmt::Display for FiatWebhookPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "provider={}", self.provider.as_ref())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportWebhookPayload {
    pub data: serde_json::Value,
}

impl SupportWebhookPayload {
    pub fn new(data: serde_json::Value) -> Self {
        Self { data }
    }
}

impl fmt::Display for SupportWebhookPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "size={} bytes", serde_json::to_vec(&self.data).map(|data| data.len()).unwrap_or_default())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricesPayload {
    pub prices: Vec<PriceData>,
}

impl PricesPayload {
    pub fn new(prices: Vec<PriceData>) -> Self {
        Self { prices }
    }
}

impl fmt::Display for PricesPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "prices={}", self.prices.len())
    }
}

#[cfg(test)]
mod tests {
    use super::{FetchTransactionsPayload, NotificationsPayload, TransactionsPayload, WalletStreamEvent, WalletStreamPayload};
    use primitives::{Chain, Transaction, TransactionIdRequest};
    use push_notification::{GorushNotification, PushNotification, PushNotificationTypes};

    fn notification(device_id: usize) -> GorushNotification {
        GorushNotification {
            tokens: vec![format!("token-{device_id}")],
            platform: 1,
            title: String::new(),
            message: String::new(),
            topic: None,
            data: PushNotification {
                notification_type: PushNotificationTypes::Test,
                data: None,
            },
            device_id: device_id.to_string(),
            chain: None,
            dry_run: None,
            sound: None,
        }
    }

    #[test]
    fn test_fetch_transactions_payload() {
        let request = TransactionIdRequest::new(Chain::Tron, "abc".to_string(), None);

        for (payload, json, display) in [
            (FetchTransactionsPayload::Transaction(request.clone()), r#"{"chain":"tron","hash":"abc"}"#, "tron_abc"),
            (
                FetchTransactionsPayload::Transactions(vec![request.clone(), request]),
                r#"[{"chain":"tron","hash":"abc"},{"chain":"tron","hash":"abc"}]"#,
                "transactions=2",
            ),
        ] {
            assert_eq!(serde_json::to_string(&payload).unwrap(), json);
            assert_eq!(serde_json::from_str::<FetchTransactionsPayload>(json).unwrap(), payload);
            assert_eq!(payload.to_string(), display);
        }
    }

    #[test]
    fn test_notifications_payload_batches_keep_every_notification_in_order() {
        let batches = NotificationsPayload::batches((0..12).map(notification).collect(), 10);

        assert_eq!(batches.iter().map(|batch| batch.notifications.len()).collect::<Vec<_>>(), vec![10, 2]);
        let device_ids: Vec<String> = batches.iter().flat_map(|batch| batch.notifications.iter().map(|n| n.device_id.clone())).collect();
        assert_eq!(device_ids, (0..12).map(|id| id.to_string()).collect::<Vec<_>>());
        assert!(NotificationsPayload::batches(vec![], 10).is_empty(), "no notifications publish no payload");
    }

    #[test]
    fn test_transactions_payload_batches_stay_within_the_message_size() {
        let transactions: Vec<Transaction> = [10, 10, 10, 5_000, 10]
            .into_iter()
            .map(|size| Transaction::mock().with_data(Some("a".repeat(size))))
            .collect();
        let max_bytes = serde_json::to_vec(&transactions[0]).unwrap().len() * 2;

        let batches = TransactionsPayload::new_with_notify(Chain::Ethereum, vec![7], transactions.clone()).batches(max_bytes).unwrap();

        assert_eq!(batches.iter().map(|batch| batch.transactions.len()).collect::<Vec<_>>(), [2, 1, 1, 1]);
        assert!(batches.iter().all(|batch| batch.should_notify_devices() && batch.blocks == [7]));
        assert_eq!(batches.into_iter().flat_map(|batch| batch.transactions).collect::<Vec<_>>(), transactions);
    }

    #[test]
    fn test_transactions_payload_should_notify_devices() {
        assert!(!TransactionsPayload::new(Chain::Ethereum, vec![]).should_notify_devices());
        assert!(TransactionsPayload::new_with_notify(Chain::Ethereum, vec![], vec![]).should_notify_devices());
    }

    #[test]
    fn test_wallet_configuration_payload_serialization() {
        let payload = WalletStreamPayload {
            wallet_id: 123,
            event: WalletStreamEvent::WalletConfiguration,
        };

        assert_eq!(serde_json::to_string(&payload).unwrap(), r#"{"wallet_id":123,"event":"walletConfiguration"}"#);
    }

    #[test]
    fn test_legacy_wallet_stream_event_deserialization() {
        let payload: WalletStreamPayload = serde_json::from_str(r#"{"wallet_id":123,"event":"Nft"}"#).unwrap();

        assert_eq!(payload.event, WalletStreamEvent::Nft);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewardsNotificationPayload {
    pub event_id: i32,
}

impl RewardsNotificationPayload {
    pub fn new(event_id: i32) -> Self {
        Self { event_id }
    }
}

impl fmt::Display for RewardsNotificationPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "event_id={}", self.event_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewardsRedemptionPayload {
    pub redemption_id: i32,
}

impl RewardsRedemptionPayload {
    pub fn new(redemption_id: i32) -> Self {
        Self { redemption_id }
    }
}

impl fmt::Display for RewardsRedemptionPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "redemption_id={}", self.redemption_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InAppNotificationPayload {
    pub wallet_id: i32,
    pub asset_id: Option<AssetId>,
    pub notification_type: NotificationType,
    pub metadata: Option<serde_json::Value>,
}

impl InAppNotificationPayload {
    pub fn new(wallet_id: i32, notification_type: NotificationType, metadata: Option<serde_json::Value>) -> Self {
        Self {
            wallet_id,
            asset_id: None,
            notification_type,
            metadata,
        }
    }

    pub fn new_with_asset(wallet_id: i32, asset_id: AssetId, notification_type: NotificationType, metadata: Option<serde_json::Value>) -> Self {
        Self {
            wallet_id,
            asset_id: Some(asset_id),
            notification_type,
            metadata,
        }
    }
}

impl fmt::Display for InAppNotificationPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.metadata {
            Some(metadata) => write!(f, "wallet_id={}, notification_type={}, metadata={}", self.wallet_id, self.notification_type.as_ref(), metadata),
            None => write!(f, "wallet_id={}, notification_type={}", self.wallet_id, self.notification_type.as_ref()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalletStreamPayload {
    pub wallet_id: i32,
    pub event: WalletStreamEvent,
}

impl fmt::Display for WalletStreamPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "wallet_id={}, {}", self.wallet_id, self.event)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WalletStreamEvent {
    #[serde(alias = "Transactions")]
    Transactions {
        transaction_ids: Vec<TransactionId>,
        asset_ids: Vec<AssetId>,
    },
    #[serde(alias = "FiatTransaction")]
    FiatTransaction,
    #[serde(alias = "Nft")]
    Nft,
    #[serde(alias = "Perpetual")]
    Perpetual,
    WalletConfiguration,
}

impl fmt::Display for WalletStreamEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WalletStreamEvent::Transactions { transaction_ids, asset_ids } => {
                write!(f, "transactions={}, assets={}", transaction_ids.len(), asset_ids.len())
            }
            WalletStreamEvent::FiatTransaction => write!(f, "fiat_transaction"),
            WalletStreamEvent::Nft => write!(f, "nft"),
            WalletStreamEvent::Perpetual => write!(f, "perpetual"),
            WalletStreamEvent::WalletConfiguration => write!(f, "wallet_configuration"),
        }
    }
}
