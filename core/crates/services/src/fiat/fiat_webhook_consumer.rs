use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use fiat::FiatProvider;
use gem_tracing::{error_with_fields, info_with_fields};
use localizer::LanguageLocalizer;
use number_formatter::BigNumberFormatter;
use primitives::{DateTime, FiatOrder, FiatProviderName, FiatPurchase, FiatQuoteType, FiatTransaction, FiatTransactionStatus, FiatTransactionUpdate, FiatWebhook, TransactionId};
use push_notification::{GorushNotification, PushNotification};
use storage::FiatTransactionRecord;
use streamer::consumer::MessageConsumer;
use streamer::{FiatWebhookPayload, NotificationsPayload, StreamProducerQueue, WalletStreamEvent, WalletStreamPayload};

use super::repository::{NotificationContext, PurchaseContext, Repository};
use super::{FiatMetrics, FiatTransactionOutcome};
use crate::notifications::Pusher;

pub struct FiatWebhookConsumer {
    pub(crate) repository: Arc<dyn Repository>,
    pub providers: Vec<Box<dyn FiatProvider + Send + Sync>>,
    pub stream_producer: Arc<dyn StreamProducerQueue>,
    metrics: Arc<dyn FiatMetrics>,
    order_timeout: Duration,
}

impl FiatWebhookConsumer {
    pub(crate) fn new(repository: Arc<dyn Repository>, providers: Vec<Box<dyn FiatProvider + Send + Sync>>, stream_producer: Arc<dyn StreamProducerQueue>, metrics: Arc<dyn FiatMetrics>, order_timeout: Duration) -> Self {
        Self {
            repository,
            providers,
            stream_producer,
            metrics,
            order_timeout,
        }
    }

    async fn add_purchase(&self, provider: FiatProviderName, update: &FiatTransactionUpdate, purchase: FiatPurchase) -> Result<(), Box<dyn Error + Send + Sync>> {
        let PurchaseContext { asset, owner } = self.repository.get_purchase_context(provider, &purchase.asset_code, &purchase.wallet_address).await?;
        let provider_transaction_id = update.provider_transaction_id.as_ref().unwrap_or(&update.transaction_id);
        let now = DateTime::now();
        let transaction = FiatTransaction {
            id: update.transaction_id.clone(),
            value: BigNumberFormatter::value_from_amount_biguint(&purchase.crypto_amount, asset.decimals)?,
            asset_id: asset.id,
            transaction_type: FiatQuoteType::Buy,
            provider,
            provider_transaction_id: Some(provider_transaction_id.clone()),
            status: FiatTransactionStatus::Pending,
            country: owner.country,
            fiat_amount: purchase.fiat_amount,
            fiat_currency: purchase.fiat_currency,
            transaction_hash: None,
            created_at: now,
            updated_at: now,
        };
        self.repository.add_fiat_transaction(transaction, owner.device_id, owner.wallet_id, owner.address_id).await?;
        info_with_fields!("added fiat purchase", provider = provider.as_ref(), provider_transaction_id = provider_transaction_id.as_str());
        Ok(())
    }

    async fn send_fiat_notification(&self, updated: &FiatTransactionRecord) -> Result<(), Box<dyn Error + Send + Sync>> {
        let NotificationContext { asset, wallet_id, devices } = self.repository.get_notification_context(updated.asset_id.clone(), updated.wallet_id, updated.address_id).await?;

        let Some(crypto_value) = updated.value.as_deref() else {
            return Ok(());
        };
        let provider = updated.provider;
        let quote_type = updated.transaction_type;
        let notifications: Vec<GorushNotification> = devices
            .iter()
            .filter_map(|device| {
                let localizer = LanguageLocalizer::new_with_language(device.locale.as_ref());
                let message = Pusher::fiat_transaction_message(&localizer, &quote_type, provider.name(), &asset, crypto_value).ok()?;
                let data = PushNotification::new_fiat_transaction(wallet_id.clone(), asset.id.clone());
                GorushNotification::from_device(device.clone(), message.title, message.message.unwrap_or_default(), data).map(|push| push.with_chain(asset.chain()))
            })
            .collect();

        self.stream_producer.publish_notifications_fiat_purchase(NotificationsPayload::new(notifications)).await?;
        Ok(())
    }
}

impl MessageConsumer<FiatWebhookPayload, bool> for FiatWebhookConsumer {
    async fn should_consume(&self, _payload: &FiatWebhookPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        Ok(true)
    }

    async fn consume(&self, payload: FiatWebhookPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        info_with_fields!("received webhook", provider = payload.provider.as_ref());

        let provider = match self.providers.iter().find(|provider| provider.name() == payload.provider) {
            Some(provider) => provider,
            None => {
                info_with_fields!("ignoring webhook for unsupported provider", provider = payload.provider.as_ref());
                return Ok(false);
            }
        };
        let provider_name = provider.name();
        let provider_id = provider_name.as_ref();

        let FiatOrder { update, purchase } = match &payload.payload {
            FiatWebhook::OrderId(order_id) => {
                info_with_fields!("fetching order status", provider = provider_id, provider_transaction_id = order_id);
                match provider.get_order(order_id).await {
                    Ok(order) => order,
                    Err(error) => {
                        error_with_fields!("get_order", &*error, provider = provider_id, provider_transaction_id = order_id);
                        return Err(error);
                    }
                }
            }
            FiatWebhook::Transaction(transaction) => FiatOrder { update: transaction.clone(), purchase: None },
            FiatWebhook::None => {
                info_with_fields!("ignoring webhook", provider = provider_id);
                return Ok(true);
            }
        };

        let reason = update.reason.clone();
        let reason_name = reason.as_ref().map(ToString::to_string).unwrap_or_default();
        let (previous, updated) = match (self.repository.update_fiat_transaction(provider_name, update.clone()).await, purchase) {
            (Err(error), purchase) if error.is_not_found() => {
                match purchase {
                    Some(purchase) => self.add_purchase(provider_name, &update, purchase).await?,
                    None => tokio::time::sleep(self.order_timeout).await,
                }
                self.repository.update_fiat_transaction(provider_name, update).await?
            }
            (result, _) => result?,
        };

        info_with_fields!(
            "processed webhook",
            provider = provider_id,
            provider_transaction_id = updated.provider_transaction_id.as_deref().unwrap_or(""),
            status = format!("{:?}", updated.status),
            quote_id = updated.quote_id.as_str(),
            transaction_hash = updated.transaction_hash.as_deref().unwrap_or(""),
            reason = reason_name
        );

        if updated.status != previous.status {
            info_with_fields!(
                "fiat order updated",
                provider = provider_id,
                transaction_type = updated.transaction_type.as_ref(),
                chain = updated.asset_id.chain.as_ref(),
                status = updated.status.as_ref(),
                provider_transaction_id = updated.provider_transaction_id.as_deref().unwrap_or(""),
                quote_id = updated.quote_id.as_str(),
                hash = updated.transaction_hash.as_deref().unwrap_or(""),
                reason = reason_name
            );
            self.metrics.record_transaction(FiatTransactionOutcome {
                provider: provider_name,
                transaction_type: updated.transaction_type,
                chain: updated.asset_id.chain,
                status: updated.status,
                reason,
            });
        }

        if updated.status == FiatTransactionStatus::Complete && previous.status != FiatTransactionStatus::Complete {
            if let Some(hash) = &updated.transaction_hash {
                let transaction_id = TransactionId::new(updated.asset_id.chain, hash.clone());
                let _ = self.stream_producer.publish_pending_transaction(transaction_id.clone()).await;
                info_with_fields!("published fiat transaction to pending", provider = provider_id, transaction_id = transaction_id.to_string());
            }

            if let Err(error) = self.send_fiat_notification(&updated).await {
                error_with_fields!("send_fiat_notification", &*error, provider = provider_id);
            }
        }

        let _ = self
            .stream_producer
            .publish_wallet_stream_events(vec![WalletStreamPayload {
                wallet_id: updated.wallet_id,
                event: WalletStreamEvent::FiatTransaction,
            }])
            .await;

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use fiat::providers::flashnet::client::FlashnetClient;
    use gem_reqwest::ReqwestClient;
    use primitives::Device;
    use streamer::QueueName;

    use super::*;
    use crate::testkit::{MemoryFiatRepository, RecordingFiatMetrics, RecordingStreamProducer};

    const ORDER_TIMEOUT: Duration = Duration::from_secs(10);

    fn consumer(repository: Arc<MemoryFiatRepository>, stream_producer: Arc<RecordingStreamProducer>, metrics: Arc<RecordingFiatMetrics>) -> FiatWebhookConsumer {
        let client = ReqwestClient::new(String::new(), gem_reqwest::reqwest_client());
        let provider = FlashnetClient::new(client, String::new(), String::new(), String::new());
        FiatWebhookConsumer::new(repository, vec![Box::new(provider)], stream_producer, metrics, ORDER_TIMEOUT)
    }

    fn order() -> FiatTransaction {
        FiatTransaction {
            provider: FiatProviderName::Flashnet,
            provider_transaction_id: Some("order".to_string()),
            ..FiatTransaction::mock()
        }
    }

    fn webhook(status: FiatTransactionStatus) -> FiatWebhookPayload {
        let update = FiatTransactionUpdate::mock("order", status, None);
        FiatWebhookPayload::new(FiatProviderName::Flashnet, serde_json::Value::Null, FiatWebhook::Transaction(update))
    }

    #[tokio::test(start_paused = true)]
    async fn test_consume_waits_for_the_order() {
        let repository = Arc::new(MemoryFiatRepository::default());
        let metrics = Arc::new(RecordingFiatMetrics::default());
        let consumer = consumer(repository.clone(), Arc::new(RecordingStreamProducer::new()), metrics.clone());
        let payload = webhook(FiatTransactionStatus::Failed);

        assert!(consumer.consume(payload.clone()).await.is_err());

        let add_order = async {
            tokio::time::sleep(ORDER_TIMEOUT / 2).await;
            repository.add_fiat_transaction(order(), 1, 2, 3).await.unwrap();
        };
        let (result, _) = tokio::join!(consumer.consume(payload), add_order);

        assert!(result.unwrap());
        assert_eq!(metrics.statuses(), vec![FiatTransactionStatus::Failed]);
    }

    #[tokio::test]
    async fn test_a_purchase_notifies_only_the_devices_with_its_address() {
        let device = |id: &str| Device { id: id.to_string(), ..Device::mock() };
        let repository = MemoryFiatRepository::default()
            .with_device(2, 3, device("owner"))
            .with_device(2, 4, device("other-address"))
            .with_device(4, 3, device("other-wallet"));
        let stream_producer = Arc::new(RecordingStreamProducer::new());
        repository.add_fiat_transaction(order(), 1, 2, 3).await.unwrap();

        consumer(Arc::new(repository), stream_producer.clone(), Arc::new(RecordingFiatMetrics::default()))
            .consume(webhook(FiatTransactionStatus::Complete))
            .await
            .unwrap();

        let notified = stream_producer
            .published()
            .into_iter()
            .filter(|(queue, _)| *queue == QueueName::NotificationsFiatPurchase)
            .flat_map(|(_, payload)| serde_json::from_value::<NotificationsPayload>(payload).unwrap().notifications)
            .map(|notification| notification.device_id)
            .collect::<Vec<_>>();
        assert_eq!(notified, ["owner"]);
    }
}
