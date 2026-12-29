use std::error::Error;
use std::io::ErrorKind;

use axum::extract::ws::{CloseFrame, Message, WebSocket, close_code};
use futures::StreamExt;
use gem_tracing::{error_fields, info_with_fields};
use http_server::ShutdownReceiver;
use redis::aio::MultiplexedConnection;
use redis::{PushInfo, PushKind};
use services::devices::DeviceStreamClient;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_tungstenite::tungstenite::Error as WsError;

use super::StreamObserverConfig;
use super::observer::StreamObserver;
use super::redis::connect;

pub async fn run(config: &StreamObserverConfig, observer: &mut StreamObserver, mut socket: WebSocket, shutdown: ShutdownReceiver) {
    let Ok((mut redis_connection, mut rx)) = connect(&config.redis_url).await else {
        error_fields!("websocket failed to setup redis connection");
        return;
    };
    info_with_fields!("websocket device stream connected", status = "ok");

    if let Err(error) = observer.subscribe_device_channel(&mut redis_connection).await {
        error_fields!("websocket failed to subscribe device channel", message = format!("{error:?}"));
        return;
    }
    stream_events(config, observer, &mut socket, &mut redis_connection, &mut rx, shutdown).await;
    let unsent_events = observer.take_events();
    if let Err(error) = config.device_stream.add_events(observer.device_id(), &unsent_events).await {
        error_fields!("websocket failed to keep unsent events", message = format!("{error:?}"));
    }
    info_with_fields!("websocket device stream disconnected", status = "ok");
}

async fn stream_events(config: &StreamObserverConfig, observer: &mut StreamObserver, socket: &mut WebSocket, redis_connection: &mut MultiplexedConnection, rx: &mut UnboundedReceiver<PushInfo>, mut shutdown: ShutdownReceiver) {
    if let Err(error) = flush_device_stream_events(observer, &config.device_stream, socket).await {
        log_stream_error("websocket failed to flush device stream events", error.as_ref());
        return;
    }

    let mut ping_interval = tokio::time::interval(config.socket.ping_interval);
    ping_interval.tick().await;
    let mut unanswered_pings = 0;
    loop {
        tokio::select! {
            biased;
            _ = shutdown.changed() => {
                let _ = socket.send(Message::Close(Some(CloseFrame { code: close_code::AWAY, reason: "server shutting down".into() }))).await;
                break;
            }
            _ = ping_interval.tick() => {
                if unanswered_pings >= config.socket.missed_pongs_limit {
                    info_with_fields!("websocket client stopped answering pings", device_id = observer.device_id());
                    break;
                }
                unanswered_pings += 1;
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            event = observer.next_event() => {
                if let Err(error) = observer.send_event(socket, event).await {
                    log_stream_error("websocket send event error", error.as_ref());
                    break;
                }
            }
            message = rx.recv() => {
                let Some(message) = message else {
                    error_fields!("websocket redis push channel closed");
                    break;
                };
                if message.kind == PushKind::Disconnection {
                    error_fields!("websocket redis connection lost");
                    break;
                }
                match observer.receive_redis_message(&message) {
                    Ok(Some(event)) => {
                        if let Err(error) = observer.send_event(socket, event).await {
                            log_stream_error("websocket send event error", error.as_ref());
                            break;
                        }
                    }
                    Ok(None) => { }
                    Err(error) => {
                        error_fields!("websocket redis message handler error", message = format!("{error:?}"));
                    }
                }
            }
            message = socket.next() => {
                match message {
                    Some(Ok(message)) => {
                        if matches!(message, Message::Pong(_)) {
                            unanswered_pings = 0;
                        }
                        if let Err(error) = observer.respond_to_ws_message(message, redis_connection, socket).await {
                            log_stream_error("websocket message handler error", error.as_ref());
                            break;
                        }
                    }
                    Some(Err(error)) => {
                        log_stream_error("websocket stream error", &error);
                        break;
                    }
                    None => {
                        break;
                    }
                }
            }
        }
    }
}

fn log_stream_error(message: &str, error: &(dyn Error + 'static)) {
    if !is_disconnect_error(error) {
        error_fields!(message, message = format!("{error:?}"));
    }
}

fn is_disconnect_error(error: &(dyn Error + 'static)) -> bool {
    let mut source = Some(error);
    while let Some(current) = source {
        if let Some(error) = current.downcast_ref::<WsError>() {
            return match error {
                WsError::Protocol(_) | WsError::ConnectionClosed | WsError::AlreadyClosed => true,
                WsError::Io(error) => [ErrorKind::BrokenPipe, ErrorKind::ConnectionReset].contains(&error.kind()),
                _ => false,
            };
        }
        source = current.source();
    }
    false
}

async fn flush_device_stream_events(observer: &mut StreamObserver, device_stream: &DeviceStreamClient, socket: &mut WebSocket) -> Result<(), Box<dyn Error + Send + Sync>> {
    let pending_events = device_stream.take_pending_events(observer.device_id()).await?;
    for (index, pending_event) in pending_events.iter().enumerate() {
        let Some(event) = observer.receive_event(pending_event.event.clone()) else {
            continue;
        };
        if let Err(error) = observer.send_event(socket, event).await {
            device_stream.restore_events(observer.device_id(), &pending_events[index..]).await?;
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{Error as IoError, ErrorKind};

    use axum::extract::ws::WebSocketUpgrade;
    use axum::{Error as AxumError, Router, routing::get};
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;
    use tokio_tungstenite::tungstenite::error::ProtocolError;

    use super::{WsError, is_disconnect_error};

    #[tokio::test]
    async fn test_is_disconnect_error_from_axum_socket() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let router = Router::new().route(
            "/",
            get(move |upgrade: WebSocketUpgrade| async move {
                upgrade.on_upgrade(move |mut socket| async move {
                    if let Some(Err(error)) = socket.recv().await {
                        sender.send(is_disconnect_error(&error)).unwrap();
                    }
                })
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await });

        let (client, _) = tokio_tungstenite::connect_async(format!("ws://{address}/")).await.unwrap();
        drop(client);

        assert!(receiver.recv().await.unwrap());
    }

    #[test]
    fn test_is_disconnect_error() {
        for error in [
            WsError::ConnectionClosed,
            WsError::AlreadyClosed,
            WsError::Protocol(ProtocolError::ResetWithoutClosingHandshake),
            WsError::Io(ErrorKind::BrokenPipe.into()),
            WsError::Io(ErrorKind::ConnectionReset.into()),
        ] {
            assert!(is_disconnect_error(&AxumError::new(error)));
        }

        assert!(is_disconnect_error(&AxumError::new(AxumError::new(WsError::ConnectionClosed))));
        assert!(!is_disconnect_error(&AxumError::new(WsError::Io(IoError::other("read failed")))));
        assert!(!is_disconnect_error(&AxumError::new(IoError::other("unrelated failure"))));
        assert!(!is_disconnect_error(&IoError::from(ErrorKind::ConnectionReset)));
    }
}
