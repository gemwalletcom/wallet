use std::sync::Arc;
use std::time::Duration;

use fiat::providers::moonpay::client::MoonPayClient;
use gem_reqwest::{ReqwestClient, reqwest_client};

use super::{MemoryFiatRepository, RecordingFiatMetrics, RecordingStreamProducer};
use crate::fiat::FiatWebhookConsumer;

impl FiatWebhookConsumer {
    pub(crate) fn mock(repository: Arc<MemoryFiatRepository>, stream_producer: Arc<RecordingStreamProducer>, metrics: Arc<RecordingFiatMetrics>, order_timeout: Duration) -> Self {
        let provider = MoonPayClient::new(ReqwestClient::new(String::new(), reqwest_client()), String::new(), String::new(), String::new());
        Self::new(repository, vec![Box::new(provider)], stream_producer, metrics, order_timeout)
    }
}
