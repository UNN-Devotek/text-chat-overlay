mod auth;
mod chat;
mod config;
mod context;
mod signin;
mod socket;
pub use auth::Token;
pub use axum::extract::ws::{CloseFrame, Message};
use axum::{
    Router,
    extract::{DefaultBodyLimit, State, WebSocketUpgrade},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use chat::Hub;
pub use config::Config;
use hyper_util::{rt::TokioIo, service::TowerToHyperService};
use std::{io, net::SocketAddr, sync::Arc};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpListener,
    sync::{Mutex, Semaphore, broadcast, watch},
    task::JoinSet,
    time::{Duration, Instant, timeout},
};

struct Rate {
    start: Instant,
    count: usize,
}
impl Default for Rate {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            count: 0,
        }
    }
}
impl Rate {
    fn allow(&mut self, max: usize) -> bool {
        if self.start.elapsed() >= Duration::from_secs(10) {
            *self = Self::default()
        }
        if self.count >= max {
            return false;
        }
        self.count += 1;
        true
    }
}
type Shared = Arc<Server>;
struct Server {
    config: Config,
    hub: Mutex<Hub>,
    slots: Arc<Semaphore>,
    pending: Arc<Semaphore>,
    frames: broadcast::Sender<(u64, Message)>,
    stop: watch::Receiver<bool>,
}
pub struct MockRelay {
    pub addr: SocketAddr,
    server: Shared,
    stop: watch::Sender<bool>,
    task: Option<tokio::task::JoinHandle<()>>,
}
impl Drop for MockRelay {
    fn drop(&mut self) {
        self.stop.send_replace(true);
    }
}
impl MockRelay {
    pub async fn start(config: Config) -> io::Result<Self> {
        config.validate().map_err(io::Error::other)?;
        let tls = config.acceptor().map_err(io::Error::other)?;
        let listener = TcpListener::bind(config.bind)
            .await
            .map_err(|_| io::Error::other("TCO_MOCK_BIND"))?;
        let addr = listener.local_addr()?;
        let (stop, rx) = watch::channel(false);
        let server = Arc::new(Server {
            pending: Arc::new(Semaphore::new(config.max_connections.div_ceil(4).min(16))),
            slots: Arc::new(Semaphore::new(config.max_connections)),
            config,
            hub: Mutex::default(),
            frames: broadcast::channel(256).0,
            stop: rx,
        });
        let app = Router::new()
            .route("/connect", get(upgrade))
            .route("/healthz", get(|| async { "ok" }))
            .route("/signin", get(signin::page).post(signin::submit))
            .layer(DefaultBodyLimit::max(16384))
            .with_state(server.clone());
        let shared = server.clone();
        let task = tokio::spawn(async move {
            let mut stop = shared.stop.clone();
            let mut jobs = JoinSet::new();
            let mut tick = tokio::time::interval(Duration::from_millis(250));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    _ = stop.changed() => break,
                    _ = tick.tick() => shared.hub.lock().await.tick(&shared.config),
                    Some(_) = jobs.join_next() => {},
                    Ok((stream, peer)) = listener.accept() => {
                        if jobs.len() >= shared.config.max_connections + 16 {
                            continue;
                        }
                        let app = app.clone().layer(axum::Extension(peer.ip()));
                        let tls = tls.clone();
                        jobs.spawn(timeout(Duration::from_secs(15), async move {
                            if let Some(tls) = tls {
                                if let Ok(io) = tls.accept(stream).await {
                                    serve(io, app).await;
                                }
                            } else {
                                serve(stream, app).await;
                            }
                        }));
                    }
                }
            }
            drop(jobs);
            drop(listener);
            let _drain = timeout(
                Duration::from_secs(3),
                shared
                    .slots
                    .acquire_many(shared.config.max_connections as u32),
            )
            .await;
        });
        Ok(Self {
            addr,
            server,
            stop,
            task: Some(task),
        })
    }
    pub fn mint(&self, name: &str, expired: bool) -> Token {
        self.server.config.mint(name, expired)
    }
    pub fn observe(&self) -> broadcast::Receiver<(u64, Message)> {
        self.server.frames.subscribe()
    }
    pub async fn fail_handshakes(&self, n: usize, status: StatusCode, retry_after: u64) {
        self.server.hub.lock().await.failure = Some((n, status, retry_after))
    }
    pub async fn early_config_and_renewal(&self) {
        self.server.hub.lock().await.early_frames = true;
    }
    pub async fn push(&self, connection: u64, frame: Message) -> bool {
        self.server.hub.lock().await.push(connection, frame)
    }
    pub async fn shutdown(mut self) -> Result<(), tokio::task::JoinError> {
        self.stop.send_replace(true);
        if let Some(task) = self.task.take() {
            task.await?
        }
        Ok(())
    }
}
async fn serve<T: AsyncRead + AsyncWrite + Unpin + Send + 'static>(io: T, app: Router) {
    let _connection = hyper::server::conn::http1::Builder::new()
        .timer(hyper_util::rt::TokioTimer::new())
        .header_read_timeout(Duration::from_secs(5))
        .keep_alive(false)
        .max_buf_size(16384)
        .serve_connection(TokioIo::new(io), TowerToHyperService::new(app))
        .with_upgrades()
        .await;
}
async fn upgrade(
    State(shared): State<Shared>,
    headers: axum::http::HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    for name in ["x-textchat-mod-version", "user-agent"] {
        if headers
            .get(name)
            .is_none_or(|value| value.as_bytes().trim_ascii().is_empty())
        {
            return StatusCode::BAD_REQUEST.into_response();
        }
    }
    let mut hub = shared.hub.lock().await;
    if let Some((n, status, retry)) = &mut hub.failure
        && *n > 0
    {
        *n -= 1;
        return (*status, [(header::RETRY_AFTER, retry.to_string())]).into_response();
    }
    let Ok(slot) = shared.pending.clone().try_acquire_owned() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    hub.next += 1;
    let id = hub.next;
    drop(hub);
    ws.max_frame_size(16384)
        .max_message_size(16384)
        .on_upgrade(move |ws| async move { socket::run(ws, shared, id, slot).await })
}
