use primitives::{AssetId, AssetPrice, AssetPriceInfo, StreamEvent, StreamMessage, StreamMessagePrices, Version, WebSocketPricePayload};
use redis::aio::MultiplexedConnection;
use services::prices::{PriceClient, price_channel};
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use crate::routes::fiat_rates::filter_fiat_rates;

#[derive(Debug, Clone, Copy)]
pub struct StreamPricesConfig {
    pub limit: usize,
    pub interval: Duration,
}

pub struct PriceHandler {
    price_client: Arc<PriceClient>,
    version: Version,
    config: StreamPricesConfig,
    assets: HashSet<AssetId>,
    prices_to_publish: HashMap<String, AssetPrice>,
    interval: tokio::time::Interval,
}

impl PriceHandler {
    pub fn new(price_client: Arc<PriceClient>, version: Version, config: StreamPricesConfig) -> Self {
        Self {
            price_client,
            version,
            config,
            assets: HashSet::new(),
            prices_to_publish: HashMap::new(),
            interval: tokio::time::interval(config.interval),
        }
    }

    pub async fn next_prices(&mut self) -> Vec<AssetPrice> {
        loop {
            self.interval.tick().await;
            if !self.prices_to_publish.is_empty() {
                return self.prices_to_publish.drain().map(|(_, price)| price).collect();
            }
        }
    }

    fn get_channel_ids(&self) -> Vec<String> {
        self.assets.iter().map(price_channel).collect()
    }

    pub fn record_price_message(&mut self, value: &[u8]) -> Result<(), Box<dyn Error + Send + Sync>> {
        let info = serde_json::from_slice::<AssetPriceInfo>(value)?;
        if !self.assets.contains(&info.asset_id) {
            return Ok(());
        }
        let price = info.as_asset_price_primitive();
        self.prices_to_publish.insert(price.asset_id.to_string(), price);
        Ok(())
    }

    pub async fn respond_to_stream_message(&mut self, message: &StreamMessage, redis_connection: &mut MultiplexedConnection) -> Result<Option<StreamEvent>, Box<dyn Error + Send + Sync>> {
        match message {
            StreamMessage::GetPrices(msg) => Ok(Some(self.get_prices(msg).await?)),
            StreamMessage::SubscribePrices(msg) => Ok(Some(self.subscribe_prices(msg, redis_connection).await?)),
            StreamMessage::AddPrices(msg) => Ok(Some(self.add_prices(msg, redis_connection).await?)),
            StreamMessage::UnsubscribePrices(msg) => Ok(Some(self.unsubscribe_prices(msg, redis_connection).await?)),
            StreamMessage::SubscribeRealtimePrices(_) | StreamMessage::UnsubscribeRealtimePrices(_) => Ok(None),
        }
    }

    async fn get_prices(&self, message: &StreamMessagePrices) -> Result<StreamEvent, Box<dyn Error + Send + Sync>> {
        self.price_event(message.assets.iter().take(self.config.limit).cloned().collect(), false).await
    }

    async fn subscribe_prices(&mut self, message: &StreamMessagePrices, redis_connection: &mut MultiplexedConnection) -> Result<StreamEvent, Box<dyn Error + Send + Sync>> {
        let old_channels = self.get_channel_ids();
        self.assets = message.assets.iter().take(self.config.limit).cloned().collect();
        self.prices_to_publish.clear();
        if !old_channels.is_empty() {
            redis_connection.unsubscribe(old_channels).await?;
        }
        let event = self.price_event(self.assets.iter().cloned().collect(), true).await?;
        redis_connection.subscribe(self.get_channel_ids()).await?;
        Ok(event)
    }

    async fn add_prices(&mut self, message: &StreamMessagePrices, redis_connection: &mut MultiplexedConnection) -> Result<StreamEvent, Box<dyn Error + Send + Sync>> {
        let capacity = self.config.limit.saturating_sub(self.assets.len());
        let new_assets: Vec<AssetId> = message.assets.iter().filter(|asset| !self.assets.contains(*asset)).take(capacity).cloned().collect();
        let new_channels: Vec<String> = new_assets.iter().map(price_channel).collect();
        self.assets.extend(new_assets);
        let event = self.price_event(self.assets.iter().cloned().collect(), false).await?;
        if !new_channels.is_empty() {
            redis_connection.subscribe(new_channels).await?;
        }
        Ok(event)
    }

    async fn unsubscribe_prices(&mut self, message: &StreamMessagePrices, redis_connection: &mut MultiplexedConnection) -> Result<StreamEvent, Box<dyn Error + Send + Sync>> {
        let removed_assets: Vec<AssetId> = message.assets.iter().filter(|asset| self.assets.contains(*asset)).cloned().collect();
        let removed_channels: Vec<String> = removed_assets.iter().map(price_channel).collect();
        for asset in &removed_assets {
            self.assets.remove(asset);
            self.prices_to_publish.remove(&asset.to_string());
        }
        let event = self.price_event(self.assets.iter().cloned().collect(), false).await?;
        redis_connection.unsubscribe(removed_channels).await?;
        Ok(event)
    }

    async fn price_event(&self, asset_ids: Vec<AssetId>, include_rates: bool) -> Result<StreamEvent, Box<dyn Error + Send + Sync>> {
        let prices = self.price_client.get_cache_prices(asset_ids).await?.into_iter().map(|x| x.as_asset_price_primitive()).collect();
        let rates = if include_rates { filter_fiat_rates(self.price_client.get_cache_fiat_rates().await?, &self.version) } else { vec![] };
        Ok(StreamEvent::Prices(WebSocketPricePayload { prices, rates }))
    }
}
