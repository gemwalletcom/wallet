use std::time::Duration;

use http_server::HttpMetrics;
use metrics::{Counter, Family, Histogram, LabelEncoder, LabelSet, MetricsRegistry, exponential_buckets};
use primitives::{Chain, PriceAlert, PriceAlertNotificationType, ScanOutcome, ScanProvider, ScanType, StreamEvent, StreamMessage};
use services::security::ScanMetrics;

const METRICS_PREFIX: &str = "api";
const UNREADABLE_STREAM_MESSAGE: &str = "unreadable";

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct ScanLabels {
    chain: Chain,
    provider: String,
    kind: &'static str,
    outcome: &'static str,
}

impl LabelSet for ScanLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("chain", self.chain.as_ref());
        encoder.add("provider", &self.provider);
        encoder.add("kind", self.kind);
        encoder.add("outcome", self.outcome);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct PriceAlertLabels {
    chain: Chain,
    notification_type: PriceAlertNotificationType,
}

impl LabelSet for PriceAlertLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("chain", self.chain.as_ref());
        encoder.add("type", self.notification_type.as_ref());
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct StreamEventLabels {
    event: &'static str,
}

impl LabelSet for StreamEventLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("event", self.event);
    }
}

pub struct Metrics {
    registry: MetricsRegistry,
    scan_latency: Family<ScanLabels, Histogram>,
    price_alerts_enabled: Family<PriceAlertLabels, Counter>,
    stream_events: Family<StreamEventLabels, Counter>,
    stream_messages: Family<StreamEventLabels, Counter>,
    http: HttpMetrics,
}

impl Metrics {
    pub fn new() -> Self {
        let scan_latency = Family::<ScanLabels, Histogram>::new_with_constructor(|| Histogram::new(exponential_buckets(10.0, 2.0, 12)));
        let mut registry = MetricsRegistry::with_prefix(METRICS_PREFIX);
        registry.register("security_scan_latency_milliseconds", "Security provider request latency", scan_latency.clone());
        let price_alerts_enabled = Family::<PriceAlertLabels, Counter>::default();
        registry.register("price_alerts_enabled", "Price alerts users enabled", price_alerts_enabled.clone());
        let stream_events = Family::<StreamEventLabels, Counter>::default();
        registry.register("stream_events", "Events sent to apps over the device stream", stream_events.clone());
        let stream_messages = Family::<StreamEventLabels, Counter>::default();
        registry.register("stream_messages", "Messages received from apps over the device stream", stream_messages.clone());
        let http = HttpMetrics::new();
        http.register(&mut registry);
        Self {
            registry,
            scan_latency,
            price_alerts_enabled,
            stream_events,
            stream_messages,
            http,
        }
    }

    pub fn record_price_alerts_enabled(&self, alerts: &[PriceAlert]) {
        for alert in alerts {
            self.price_alerts_enabled
                .get_or_create(&PriceAlertLabels {
                    chain: alert.asset_id.chain,
                    notification_type: alert.notification_type(),
                })
                .inc();
        }
    }

    pub fn record_stream_event(&self, event: &StreamEvent) {
        self.stream_events.get_or_create(&StreamEventLabels { event: event.into() }).inc();
    }

    pub fn record_stream_message(&self, message: Option<&StreamMessage>) {
        let event = message.map_or(UNREADABLE_STREAM_MESSAGE, Into::into);
        self.stream_messages.get_or_create(&StreamEventLabels { event }).inc();
    }

    pub fn http(&self) -> &HttpMetrics {
        &self.http
    }

    pub fn encode(&self) -> String {
        self.registry.encode()
    }
}

impl ScanMetrics for Metrics {
    fn record_scan(&self, chain: Chain, provider: ScanProvider, scan_type: ScanType, outcome: ScanOutcome, latency: Duration) {
        self.scan_latency
            .get_or_create(&ScanLabels {
                chain,
                provider: provider.as_ref().to_string(),
                kind: scan_type.into(),
                outcome: outcome.into(),
            })
            .observe(latency.as_secs_f64() * 1000.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::response::ErrorDetail;
    use primitives::{PriceAlertDirection, StreamMessagePrices, StreamWalletUpdate, WalletId};

    #[test]
    fn test_metrics_provider_outcomes() {
        let metrics = Metrics::new();
        metrics.record_scan(Chain::Ethereum, ScanProvider::HashDit, ScanType::Address, ScanOutcome::Clean, Duration::from_millis(125));
        metrics.record_scan(Chain::Ethereum, ScanProvider::HashDit, ScanType::Address, ScanOutcome::Malicious, Duration::from_secs(2));
        metrics.record_scan(Chain::Ethereum, ScanProvider::HashDit, ScanType::Website, ScanOutcome::Error, Duration::from_millis(62500));
        metrics.record_scan(Chain::Ethereum, ScanProvider::GoPlus, ScanType::Address, ScanOutcome::Clean, Duration::from_millis(5));
        let body = metrics.encode();
        let mut samples: Vec<_> = body
            .lines()
            .filter(|line| line.starts_with("api_security_scan_latency_milliseconds_count{") || line.starts_with("api_security_scan_latency_milliseconds_sum{"))
            .collect();
        samples.sort_unstable();
        assert_eq!(
            samples,
            vec![
                "api_security_scan_latency_milliseconds_count{chain=\"ethereum\",provider=\"goplus\",kind=\"address\",outcome=\"clean\"} 1",
                "api_security_scan_latency_milliseconds_count{chain=\"ethereum\",provider=\"hashdit\",kind=\"address\",outcome=\"clean\"} 1",
                "api_security_scan_latency_milliseconds_count{chain=\"ethereum\",provider=\"hashdit\",kind=\"address\",outcome=\"malicious\"} 1",
                "api_security_scan_latency_milliseconds_count{chain=\"ethereum\",provider=\"hashdit\",kind=\"website\",outcome=\"error\"} 1",
                "api_security_scan_latency_milliseconds_sum{chain=\"ethereum\",provider=\"goplus\",kind=\"address\",outcome=\"clean\"} 5.0",
                "api_security_scan_latency_milliseconds_sum{chain=\"ethereum\",provider=\"hashdit\",kind=\"address\",outcome=\"clean\"} 125.0",
                "api_security_scan_latency_milliseconds_sum{chain=\"ethereum\",provider=\"hashdit\",kind=\"address\",outcome=\"malicious\"} 2000.0",
                "api_security_scan_latency_milliseconds_sum{chain=\"ethereum\",provider=\"hashdit\",kind=\"website\",outcome=\"error\"} 62500.0",
            ]
        );
    }

    #[test]
    fn test_metrics_price_alerts_enabled() {
        let metrics = Metrics::new();
        let price = PriceAlert {
            price_direction: Some(PriceAlertDirection::Up),
            ..PriceAlert::mock(Chain::Bitcoin, Some(1.0))
        };
        metrics.record_price_alerts_enabled(&[price.clone(), price, PriceAlert::mock(Chain::Solana, None)]);
        let body = metrics.encode();

        assert!(body.contains(r#"api_price_alerts_enabled_total{chain="bitcoin",type="price"} 2"#));
        assert!(body.contains(r#"api_price_alerts_enabled_total{chain="solana",type="auto"} 1"#));
    }

    #[test]
    fn test_metrics_stream_events() {
        let metrics = Metrics::new();
        let wallet_configuration = StreamEvent::WalletConfiguration(StreamWalletUpdate {
            wallet_id: WalletId::Multicoin("0x1".to_string()),
        });
        let error = StreamEvent::Error(ErrorDetail { message: String::new(), data: None });
        metrics.record_stream_event(&wallet_configuration);
        metrics.record_stream_event(&wallet_configuration);
        metrics.record_stream_event(&error);
        metrics.record_stream_message(Some(&StreamMessage::SubscribePrices(StreamMessagePrices { assets: vec![] })));
        metrics.record_stream_message(None);
        let body = metrics.encode();

        assert!(body.contains(r#"api_stream_events_total{event="walletConfiguration"} 2"#));
        assert!(body.contains(r#"api_stream_events_total{event="error"} 1"#));
        assert!(body.contains(r#"api_stream_messages_total{event="subscribePrices"} 1"#));
        assert!(body.contains(r#"api_stream_messages_total{event="unreadable"} 1"#));
    }
}
