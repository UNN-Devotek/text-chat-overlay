use super::{
    codec,
    wire::{ClientFrame, ServerFrame},
};
use crate::{config, ids::Id};
use futures_util::{SinkExt, StreamExt, future::select_ok};
use std::{io::ErrorKind, time::Duration};
use tokio::{
    net::{TcpStream, lookup_host},
    sync::{mpsc, oneshot},
    time::{Instant, MissedTickBehavior, interval_at, sleep, timeout},
};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, client_async_tls_with_config,
    tungstenite::{
        Bytes, Error, Message, client::IntoClientRequest, error::ProtocolError,
        handshake::client::Request, http::HeaderValue, protocol::WebSocketConfig,
    },
};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const PING_INTERVAL: Duration = Duration::from_secs(30);
/// Shorter than the time chat waits for the echo of a message.
const PING_TIMEOUT: Duration = Duration::from_secs(8);
const NEXT_ADDRESS: Duration = Duration::from_millis(250);
const MAX_INBOUND: usize = 4 * 1024 * 1024;
const MAX_RETRY_AFTER: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Http {
        status: u16,
        retry_after: Option<Duration>,
    },
    Remote(Option<u16>),
    Protocol,
    Certificate,
    Configuration,
    Io,
    Overload,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteResult {
    Written,
    Unwritten,
    TooLarge,
    Uncertain,
}

#[derive(Debug)]
pub enum Event {
    Opened,
    Frame(ServerFrame),
    Write(WriteResult),
    Closed(Failure),
}

#[derive(Debug)]
pub struct Output {
    pub generation: Id,
    pub event: Event,
}

pub struct Connection {
    writes: mpsc::Sender<ClientFrame>,
    close: oneshot::Sender<()>,
}

impl Connection {
    /// Spawn the returned future once on the existing runtime and drain outputs in order.
    pub fn open(
        generation: Id,
    ) -> (
        Self,
        mpsc::Receiver<Output>,
        impl Future<Output = ()> + Send,
    ) {
        Self::start(generation, config::RELAY_URL.map(str::to_owned))
    }

    fn start(
        generation: Id,
        url: Option<String>,
    ) -> (
        Self,
        mpsc::Receiver<Output>,
        impl Future<Output = ()> + Send,
    ) {
        let (writes, mut queue) = mpsc::channel(32);
        let (close, mut stop) = oneshot::channel();
        let (tx, rx) = mpsc::channel(128);
        let task = async move {
            let output = Emitter { generation, tx };
            let reason = run(url, &mut queue, &mut stop, &output).await;
            queue.close();
            while queue.recv().await.is_some() {
                if !output.finish(Event::Write(WriteResult::Unwritten)).await {
                    return;
                }
            }
            output.finish(Event::Closed(reason)).await;
        };
        (Self { writes, close }, rx, task)
    }

    /// Each accepted frame produces one FIFO write result before Closed.
    pub fn write(&self, frame: ClientFrame) -> Result<(), Failure> {
        self.writes.try_send(frame).map_err(|e| match e {
            mpsc::error::TrySendError::Full(_) => Failure::Overload,
            mpsc::error::TrySendError::Closed(_) => Failure::Local,
        })
    }

    /// Drain the receiver through Closed before opening the next connection.
    pub fn close(self) {
        let _ = self.close.send(());
    }
}

struct Emitter {
    generation: Id,
    tx: mpsc::Sender<Output>,
}
impl Emitter {
    async fn finish(&self, event: Event) -> bool {
        self.tx
            .send(Output {
                generation: self.generation,
                event,
            })
            .await
            .is_ok()
    }
}

fn request(url: &str) -> Result<Request, Failure> {
    let mut request = format!("{}/connect", url.trim_end_matches('/'))
        .into_client_request()
        .map_err(|_| Failure::Configuration)?;
    let uri = request.uri();
    if uri.scheme_str() != Some("wss")
        || uri.path() != "/connect"
        || uri.query().is_some()
        || (cfg!(feature = "prod") && uri.port_u16().is_some_and(|p| p != 443))
    {
        return Err(Failure::Configuration);
    }
    let headers = request.headers_mut();
    headers.insert(
        "x-textchat-mod-version",
        HeaderValue::from_static(env!("CARGO_PKG_VERSION")),
    );
    headers.insert(
        "user-agent",
        HeaderValue::from_static(concat!("Fallout 76 Overlay v", env!("CARGO_PKG_VERSION"))),
    );
    Ok(request)
}

#[cfg(feature = "loopback-relay")]
#[allow(deprecated)] // The pinned rustls features select ring for both clients.
fn test_connector() -> Result<Connector, Failure> {
    use rustls::{
        ClientConfig, RootCertStore,
        pki_types::{CertificateDer, pem::PemObject},
    };
    let mut roots = RootCertStore::empty();
    let ca = CertificateDer::from_pem_slice(include_bytes!("../../../tests/relay/tls/ca.pem"))
        .map_err(|_| Failure::Configuration)?;
    roots.add(ca).map_err(|_| Failure::Configuration)?;
    Ok(Connector::Rustls(
        ClientConfig::builder_with_provider(rustls::crypto::ring::default_provider().into())
            .with_safe_default_protocol_versions()
            .map_err(|_| Failure::Configuration)?
            .with_root_certificates(roots)
            .with_no_client_auth()
            .into(),
    ))
}

async fn connect(url: &str, connector: Option<Connector>) -> Result<Socket, Failure> {
    let limits = WebSocketConfig::default()
        .max_frame_size(Some(MAX_INBOUND))
        .max_message_size(Some(MAX_INBOUND));
    let request = request(url)?;
    let uri = request.uri();
    let host = uri.host().ok_or(Failure::Configuration)?.to_owned();
    let stream = dial(&host, uri.port_u16().unwrap_or(443))
        .await
        .map_err(|_| Failure::Io)?;
    client_async_tls_with_config(request, stream, Some(limits), connector)
        .await
        .map(|(socket, _)| socket)
        .map_err(classify)
}

/// Starts the next address before the previous one fails, so that a dead IPv6 route costs little time.
async fn dial(host: &str, port: u16) -> std::io::Result<TcpStream> {
    let attempts: Vec<_> = lookup_host((host, port))
        .await?
        .zip(0..)
        .map(|(address, index)| {
            Box::pin(async move {
                sleep(NEXT_ADDRESS * index).await;
                TcpStream::connect(address).await
            })
        })
        .collect();
    if attempts.is_empty() {
        return Err(ErrorKind::HostUnreachable.into());
    }
    select_ok(attempts).await.map(|(stream, _)| stream)
}

async fn upgrade(url: Option<String>) -> Result<Socket, Failure> {
    let url = url.ok_or(Failure::Configuration)?;
    #[cfg(feature = "loopback-relay")]
    let connector = Some(test_connector()?);
    #[cfg(not(feature = "loopback-relay"))]
    let connector = None;
    connect(&url, connector).await
}

fn classify(error: Error) -> Failure {
    match error {
        Error::Http(response) => {
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|s| s.parse().ok())
                .map(|seconds| Duration::from_secs(seconds).min(MAX_RETRY_AFTER));
            Failure::Http {
                status: response.status().as_u16(),
                retry_after,
            }
        }
        Error::Tls(_) => Failure::Certificate,
        Error::Io(e) if untrusted(&e) => Failure::Certificate,
        Error::Io(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidInput) => {
            Failure::Configuration
        }
        Error::Io(_)
        | Error::ConnectionClosed
        | Error::AlreadyClosed
        | Error::Protocol(
            ProtocolError::ResetWithoutClosingHandshake | ProtocolError::HandshakeIncomplete,
        ) => Failure::Io,
        Error::Url(_) => Failure::Configuration,
        _ => Failure::Protocol,
    }
}

fn untrusted(error: &std::io::Error) -> bool {
    error
        .get_ref()
        .and_then(|e| e.downcast_ref::<rustls::Error>())
        .is_some_and(|e| {
            matches!(
                e,
                rustls::Error::InvalidCertificate(_) | rustls::Error::NoCertificatesPresented
            )
        })
}

enum Ready {
    Close,
    Incoming(Option<Result<Message, Error>>),
    Send(ClientFrame),
    Ping,
}

async fn run(
    url: Option<String>,
    queue: &mut mpsc::Receiver<ClientFrame>,
    stop: &mut oneshot::Receiver<()>,
    output: &Emitter,
) -> Failure {
    let mut socket = tokio::select! {
        _ = &mut *stop => return Failure::Local,
        result = upgrade(url) => match result { Ok(s) => s, Err(e) => return e },
    };
    if !output.finish(Event::Opened).await {
        return Failure::Local;
    }
    let mut ping = interval_at(Instant::now() + PING_INTERVAL, PING_INTERVAL);
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // Only a relay that answered a Ping before is expected to answer the next one.
    let mut answers = false;
    let mut silent = false;
    loop {
        let ready = tokio::select! {
            biased;
            _ = &mut *stop => Ready::Close,
            ready = async {
                tokio::select! {
                    incoming = socket.next() => Ready::Incoming(incoming),
                    frame = queue.recv() => frame.map_or(Ready::Close, Ready::Send),
                    _ = ping.tick() => Ready::Ping,
                }
            } => ready,
        };
        let event = match ready {
            Ready::Close => {
                let _ = timeout(WRITE_TIMEOUT, socket.close(None)).await;
                return Failure::Local;
            }
            Ready::Incoming(incoming) => {
                if std::mem::take(&mut silent) {
                    ping.reset();
                }
                answers |= matches!(incoming, Some(Ok(Message::Pong(_))));
                match receive(&mut socket, incoming).await {
                    Ok(Some(frame)) => Event::Frame(frame),
                    Ok(None) => continue,
                    Err(e) => return e,
                }
            }
            Ready::Ping if silent => return Failure::Io,
            Ready::Ping => {
                if !matches!(
                    timeout(WRITE_TIMEOUT, socket.send(Message::Ping(Bytes::new()))).await,
                    Ok(Ok(()))
                ) {
                    return Failure::Io;
                }
                silent = answers;
                if answers {
                    ping.reset_after(PING_TIMEOUT);
                }
                continue;
            }
            Ready::Send(frame) => {
                if !silent {
                    ping.reset_immediately();
                }
                Event::Write(send(&mut socket, &frame).await)
            }
        };
        let uncertain = matches!(event, Event::Write(WriteResult::Uncertain));
        if let Err(full) = output.tx.try_send(Output {
            generation: output.generation,
            event,
        }) {
            drop(socket);
            output.finish(full.into_inner().event).await;
            return Failure::Overload;
        }
        if uncertain {
            return Failure::Io;
        }
    }
}

async fn send(socket: &mut Socket, frame: &ClientFrame) -> WriteResult {
    let text = codec::encode(frame);
    if text.len() > 16 * 1024 {
        return WriteResult::TooLarge;
    }
    match timeout(WRITE_TIMEOUT, socket.send(Message::text(text))).await {
        Ok(Ok(())) => WriteResult::Written,
        _ => WriteResult::Uncertain,
    }
}

async fn receive(
    socket: &mut Socket,
    incoming: Option<Result<Message, Error>>,
) -> Result<Option<ServerFrame>, Failure> {
    match incoming.ok_or(Failure::Io)?.map_err(classify)? {
        Message::Text(text) => return Ok(codec::decode(&text)),
        // Frames behind the Ping can still wait to be read after the relay closed the connection.
        Message::Ping(_) => {
            let _ = timeout(WRITE_TIMEOUT, socket.flush()).await;
        }
        Message::Close(frame) => {
            let _ = timeout(WRITE_TIMEOUT, socket.flush()).await;
            return Err(Failure::Remote(frame.map(|f| f.code.into())));
        }
        _ => {}
    }
    Ok(None)
}

#[cfg(all(test, feature = "loopback-relay"))]
mod tests;
