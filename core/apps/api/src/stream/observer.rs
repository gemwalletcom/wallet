use std::error::Error;

use axum::extract::ws::{Message, WebSocket};
use gem_tracing::info_with_fields;
use primitives::response::ErrorDetail;
use primitives::{StreamEvent, StreamMessage, WebSocketPricePayload, device_stream_channel};
use redis::PushInfo;
use redis::aio::MultiplexedConnection;
use std::sync::Arc;

use super::price_handler::PriceHandler;
use super::redis::decode_push_message;
use super::transactions_handler::TransactionsHandler;
use crate::metrics::Metrics;

pub struct StreamObserver {
    device_id: String,
    device_channel: String,
    price_handler: PriceHandler,
    transactions_handler: TransactionsHandler,
    metrics: Arc<Metrics>,
}

impl StreamObserver {
    pub fn new(device_id: String, price_handler: PriceHandler, transactions_handler: TransactionsHandler, metrics: Arc<Metrics>) -> Self {
        let device_channel = device_stream_channel(&device_id);
        Self {
            device_id,
            device_channel,
            price_handler,
            transactions_handler,
            metrics,
        }
    }

    pub async fn next_event(&mut self) -> StreamEvent {
        tokio::select! {
            prices = self.price_handler.next_prices() => StreamEvent::Prices(WebSocketPricePayload { prices, rates: vec![] }),
            update = self.transactions_handler.next_update() => StreamEvent::Transactions(update),
        }
    }

    pub fn receive_event(&mut self, event: StreamEvent) -> Option<StreamEvent> {
        match event {
            StreamEvent::Transactions(update) => self.transactions_handler.record_update(update).map(StreamEvent::Transactions),
            event => Some(event),
        }
    }

    pub fn take_events(&mut self) -> Vec<StreamEvent> {
        self.transactions_handler.take_updates().into_iter().map(StreamEvent::Transactions).collect()
    }

    pub async fn subscribe_device_channel(&self, redis_connection: &mut MultiplexedConnection) -> Result<(), Box<dyn Error + Send + Sync>> {
        redis_connection.subscribe(&self.device_channel).await?;
        Ok(())
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub async fn respond_to_ws_message(&mut self, message: Message, redis_connection: &mut MultiplexedConnection, socket: &mut WebSocket) -> Result<(), Box<dyn Error + Send + Sync>> {
        match message {
            Message::Binary(data) => self.respond_to_message_payload(&data, redis_connection, socket).await,
            Message::Text(text) => self.respond_to_message_payload(text.as_bytes(), redis_connection, socket).await,
            Message::Ping(data) => Ok(socket.send(Message::Pong(data)).await?),
            Message::Close(_) => {
                info_with_fields!("websocket client closed connection gracefully", status = "ok");
                Ok(())
            }
            Message::Pong(_) => Ok(()),
        }
    }

    async fn respond_to_message_payload(&mut self, data: &[u8], redis_connection: &mut MultiplexedConnection, socket: &mut WebSocket) -> Result<(), Box<dyn Error + Send + Sync>> {
        let message = serde_json::from_slice::<StreamMessage>(data);
        self.metrics.record_stream_message(message.as_ref().ok());
        let message = match message {
            Ok(message) => message,
            Err(error) => {
                info_with_fields!("websocket rejected unreadable message", device_id = self.device_id.as_str(), error = error.to_string());
                let detail = ErrorDetail { message: error.to_string(), data: None };
                return self.send_event(socket, StreamEvent::Error(detail)).await;
            }
        };
        if let Some(event) = self.price_handler.respond_to_stream_message(&message, redis_connection).await? {
            self.send_event(socket, event).await?;
        }
        Ok(())
    }

    pub fn receive_redis_message(&mut self, message: &PushInfo) -> Result<Option<StreamEvent>, Box<dyn Error + Send + Sync>> {
        let Some((channel, value)) = decode_push_message(message) else {
            return Ok(None);
        };

        if channel == self.device_channel {
            Ok(self.receive_event(serde_json::from_slice::<StreamEvent>(value)?))
        } else {
            self.price_handler.record_price_message(value)?;
            Ok(None)
        }
    }

    pub async fn send_event(&mut self, socket: &mut WebSocket, event: StreamEvent) -> Result<(), Box<dyn Error + Send + Sync>> {
        let StreamEvent::Transactions(update) = event else {
            return self.send(socket, event).await;
        };
        let result = self.send(socket, StreamEvent::Transactions(self.transactions_handler.with_details(update.clone()).await)).await;
        if result.is_err() {
            self.transactions_handler.record_update(update);
        }
        result
    }

    async fn send(&self, socket: &mut WebSocket, event: StreamEvent) -> Result<(), Box<dyn Error + Send + Sync>> {
        let text = serde_json::to_string(&event)?;
        socket.send(Message::Text(text.into())).await?;
        self.metrics.record_stream_event(&event);
        Ok(())
    }
}
