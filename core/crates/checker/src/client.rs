use std::collections::HashMap;
use std::future::ready;

use futures::stream::{self, BoxStream};
use futures::{SinkExt, Stream, StreamExt, TryFutureExt, TryStreamExt};
use gem_client::{ClientError, Response};
use gem_reqwest::{ReqwestClient, Service, builder, service_user_agent};
use reqwest::header::{CONNECTION, HeaderValue, SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_VERSION, UPGRADE};
use reqwest::{Client, Error, Request, RequestBuilder, StatusCode, Url};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::handshake::client::generate_key;
use tokio_tungstenite::tungstenite::protocol::Role;
use tokio_tungstenite::tungstenite::{Error as SocketError, Message};

pub trait CheckClient: Send + Sync {
    fn send(&self, request: Request) -> BoxStream<'_, Result<Response, ClientError>>;
}

pub struct HttpCheckClient {
    http: Client,
    websocket: Client,
}

impl HttpCheckClient {
    pub fn new() -> Result<Self, Error> {
        let user_agent = service_user_agent(Service::Checker, None);
        Ok(Self {
            http: builder().user_agent(&user_agent).build()?,
            websocket: builder().user_agent(&user_agent).http1_only().build()?,
        })
    }

    async fn messages(&self, mut request: Request) -> Result<impl Stream<Item = Result<Response, ClientError>>, ClientError> {
        let message = request.body_mut().take().and_then(|body| body.as_bytes().map(|bytes| String::from_utf8_lossy(bytes).into_owned()));
        let scheme = if request.url().scheme() == "ws" { "http" } else { "https" };
        request.url_mut().set_scheme(scheme).map_err(|()| ClientError::Network("invalid websocket URL".into()))?;
        let key = generate_key().parse().map_err(|_| ClientError::Network("invalid websocket key".into()))?;
        request.headers_mut().extend([
            (CONNECTION, HeaderValue::from_static("Upgrade")),
            (UPGRADE, HeaderValue::from_static("websocket")),
            (SEC_WEBSOCKET_VERSION, HeaderValue::from_static("13")),
            (SEC_WEBSOCKET_KEY, key),
        ]);

        let response = self.websocket.execute(request).await.map_err(ReqwestClient::map_reqwest_error)?;
        if response.status() != StatusCode::SWITCHING_PROTOCOLS {
            return Err(ClientError::Http {
                status: response.status().as_u16(),
                body: response.bytes().await.unwrap_or_default().to_vec(),
            });
        }
        let connection = response.upgrade().await.map_err(ReqwestClient::map_reqwest_error)?;
        let mut socket = WebSocketStream::from_raw_socket(connection, Role::Client, None).await;
        if let Some(message) = message {
            socket.send(Message::text(message)).await.map_err(network_error)?;
        }
        Ok(socket
            .try_filter(|message| ready(message.is_text() || message.is_binary()))
            .map_ok(|message| Response {
                status: None,
                headers: HashMap::new(),
                data: message.into_data().to_vec(),
            })
            .map_err(network_error))
    }
}

impl CheckClient for HttpCheckClient {
    fn send(&self, request: Request) -> BoxStream<'_, Result<Response, ClientError>> {
        if is_websocket(request.url()) {
            return self.messages(request).try_flatten_stream().boxed();
        }
        let client = ReqwestClient::new(String::new(), self.http.clone());
        stream::once(async move { client.send(RequestBuilder::from_parts(self.http.clone(), request)).await }).boxed()
    }
}

pub(crate) fn is_websocket(url: &Url) -> bool {
    ["ws", "wss"].contains(&url.scheme())
}

fn network_error(error: SocketError) -> ClientError {
    ClientError::Network(error.to_string())
}
