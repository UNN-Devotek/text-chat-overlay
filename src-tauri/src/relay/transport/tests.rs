use super::*;
use crate::{
    account::Credential,
    ids::{Channel, PlayerId},
    relay::wire::{AuthErrorCode, GameContext, OutgoingMessage},
};
use mock_relay::{Config, Message as MockMessage, MockRelay};
use tokio::io::AsyncReadExt;
use tokio_tungstenite::tungstenite::http::{Response, StatusCode};

async fn next(rx: &mut mpsc::Receiver<Output>) -> Event {
    let output = timeout(Duration::from_secs(4), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.generation, Id(7));
    output.event
}

async fn relay(ip: [u8; 4]) -> (MockRelay, Option<String>) {
    let mut config = Config::new("a".repeat(16), "b".repeat(32));
    config.bind = (ip, 0).into();
    config.simulate_peers = true;
    config.tls = Some((
        "../tests/relay/tls/localhost.pem".into(),
        "../tests/relay/tls/localhost.key".into(),
    ));
    let relay = MockRelay::start(config).await.unwrap();
    let url = Some(format!("wss://{}", relay.addr));
    (relay, url)
}

async fn authenticated(
    relay: &MockRelay,
    url: Option<String>,
) -> (Connection, mpsc::Receiver<Output>) {
    let (handle, mut events, task) = Connection::start(Id(7), url);
    tokio::spawn(task);
    assert!(matches!(next(&mut events).await, Event::Opened));
    let t = relay.mint("Alpha", false);
    handle
        .write(ClientFrame::Auth {
            credential: Credential {
                id: PlayerId(t.id.try_into().unwrap()),
                name: None,
                token: t.token.into(),
                expires_ms: 0,
            },
            last_msg_got: None,
        })
        .unwrap();
    assert!(matches!(
        next(&mut events).await,
        Event::Write(WriteResult::Written)
    ));
    assert!(matches!(
        next(&mut events).await,
        Event::Frame(ServerFrame::Connected { .. })
    ));
    assert!(matches!(
        next(&mut events).await,
        Event::Frame(ServerFrame::Config)
    ));
    (handle, events)
}

#[tokio::test]
async fn a_renewal_survives_a_full_queue() {
    let (relay, url) = relay([127, 0, 0, 1]).await;
    let mut observed = relay.observe();
    let (_handle, mut events) = authenticated(&relay, url).await;
    let (id, _) = observed.recv().await.unwrap();
    let row = r#"{"type":"message","timestamp":1,"sender":"A","message":"a","channel":1}"#;
    let renewal = r#"{"type":"newAuthToken","token":"next","expires_at":1}"#;
    for text in std::iter::repeat_n(row, 128).chain([renewal]) {
        assert!(relay.push(id, MockMessage::text(text)).await);
    }
    // The mock relay sees the end of the connection only after the queue ran full.
    timeout(Duration::from_secs(4), async {
        while relay.push(id, MockMessage::Ping(vec![].into())).await {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    for _ in 0..128 {
        assert!(matches!(
            next(&mut events).await,
            Event::Frame(ServerFrame::Message(_))
        ));
    }
    assert!(matches!(
        next(&mut events).await,
        Event::Frame(ServerFrame::NewAuthToken { .. })
    ));
    assert!(matches!(
        next(&mut events).await,
        Event::Closed(Failure::Overload)
    ));
    relay.shutdown().await.unwrap();
}

#[tokio::test]
async fn closing_reports_frames_that_were_never_sent() {
    let (relay, url) = relay([127, 0, 0, 1]).await;
    let (handle, mut events) = authenticated(&relay, url).await;
    handle.write(ClientFrame::GameContext(None)).unwrap();
    handle.close();
    assert!(matches!(
        next(&mut events).await,
        Event::Write(WriteResult::Unwritten)
    ));
    assert!(matches!(
        next(&mut events).await,
        Event::Closed(Failure::Local)
    ));
    relay.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_certificate_for_another_name_is_refused() {
    let (relay, url) = relay([127, 0, 0, 2]).await;
    let (_handle, mut events, task) = Connection::start(Id(7), url);
    tokio::spawn(task);
    assert!(matches!(
        next(&mut events).await,
        Event::Closed(Failure::Certificate)
    ));
    relay.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_connection_that_stops_answering_ends_soon_after_a_message() {
    let (relay, _) = relay([127, 0, 0, 1]).await;
    let mut observed = relay.observe();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Some(format!("wss://{}", listener.local_addr().unwrap()));
    let (freeze, frozen) = oneshot::channel::<()>();
    let upstream = relay.addr;
    tokio::spawn(async move {
        let (mut client, _) = listener.accept().await.unwrap();
        let mut server = TcpStream::connect(upstream).await.unwrap();
        tokio::select! {
            _ = tokio::io::copy_bidirectional(&mut client, &mut server) => {}
            _ = frozen => std::future::pending().await,
        }
    });
    let (handle, mut events) = authenticated(&relay, url).await;
    while !matches!(observed.recv().await.unwrap().1, MockMessage::Ping(_)) {}
    sleep(Duration::from_millis(200)).await;
    freeze.send(()).unwrap();
    handle.write(ClientFrame::GameContext(None)).unwrap();
    assert!(matches!(
        next(&mut events).await,
        Event::Write(WriteResult::Written)
    ));
    let ended = timeout(PING_TIMEOUT + Duration::from_secs(2), events.recv()).await;
    assert!(matches!(
        ended.unwrap().unwrap().event,
        Event::Closed(Failure::Io)
    ));
}

#[tokio::test]
async fn frames_behind_a_ping_survive_the_end_of_the_connection() {
    let (relay, _) = relay([127, 0, 0, 1]).await;
    let mut observed = relay.observe();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Some(format!("wss://{}", listener.local_addr().unwrap()));
    let (hold, held) = oneshot::channel::<()>();
    let upstream = relay.addr;
    tokio::spawn(async move {
        let (mut client, _) = listener.accept().await.unwrap();
        let mut server = TcpStream::connect(upstream).await.unwrap();
        tokio::select! {
            _ = tokio::io::copy_bidirectional(&mut client, &mut server) => {}
            _ = held => {}
        }
        let mut bytes = Vec::new();
        let _ = timeout(Duration::from_millis(500), server.read_to_end(&mut bytes)).await;
        // Without an await in between, the client finds the frames and the reset together.
        client.set_zero_linger().unwrap();
        assert_eq!(client.try_write(&bytes).unwrap(), bytes.len());
    });
    let (_handle, mut events) = authenticated(&relay, url).await;
    let (id, _) = observed.recv().await.unwrap();
    hold.send(()).unwrap();
    sleep(Duration::from_millis(100)).await;
    let renewal = r#"{"type":"newAuthToken","token":"next","expiresAt":1}"#;
    assert!(relay.push(id, MockMessage::Ping(vec![].into())).await);
    assert!(relay.push(id, MockMessage::text(renewal)).await);
    assert!(matches!(
        next(&mut events).await,
        Event::Frame(ServerFrame::NewAuthToken { .. })
    ));
    assert!(matches!(
        next(&mut events).await,
        Event::Closed(Failure::Io)
    ));
}

#[test]
fn a_relay_cannot_stop_retries_for_more_than_an_hour() {
    let response = Response::builder()
        .status(StatusCode::TOO_MANY_REQUESTS)
        .header("retry-after", "999999")
        .body(None)
        .unwrap();
    assert_eq!(
        classify(Error::Http(Box::new(response))),
        Failure::Http {
            status: 429,
            retry_after: Some(Duration::from_secs(3600))
        }
    );
}

#[test]
fn only_an_untrusted_certificate_stops_retries() {
    let tls = |error| classify(Error::Io(std::io::Error::other(error)));
    assert_eq!(
        tls(rustls::Error::AlertReceived(
            rustls::AlertDescription::InternalError
        )),
        Failure::Io
    );
    assert_eq!(
        tls(rustls::Error::InvalidCertificate(
            rustls::CertificateError::UnknownIssuer
        )),
        Failure::Certificate
    );
}

#[tokio::test]
async fn tls_rejection_auth_ping_echo_and_close() {
    let (relay, url) = relay([127, 0, 0, 1]).await;
    relay
        .fail_handshakes(1, StatusCode::TOO_MANY_REQUESTS, 8)
        .await;
    let (_handle, mut events, task) = Connection::start(Id(7), url.clone());
    tokio::spawn(task);
    assert!(
        matches!(next(&mut events).await,Event::Closed(Failure::Http{status:429,retry_after:Some(d)}) if d==Duration::from_secs(8))
    );
    let mut observed = relay.observe();
    let (handle, mut events) = authenticated(&relay, url).await;
    let (id, _) = observed.recv().await.unwrap();
    for bytes in [vec![], vec![255, 0, 1]] {
        assert!(
            relay
                .push(id, MockMessage::Ping(bytes.clone().into()))
                .await
        );
        let answer = async {
            loop {
                if let MockMessage::Pong(payload) = observed.recv().await.unwrap().1 {
                    return payload;
                }
            }
        };
        let answer = timeout(Duration::from_secs(3), answer).await.unwrap();
        assert_eq!(answer, bytes);
    }
    handle
        .write(ClientFrame::Message(OutgoingMessage {
            channel: Channel::Global,
            message: "hello".into(),
            whisper_target: None,
        }))
        .unwrap();
    assert!(matches!(
        next(&mut events).await,
        Event::Write(WriteResult::Written)
    ));
    assert!(
        matches!(next(&mut events).await,Event::Frame(ServerFrame::Message(m)) if m.message=="hello")
    );
    handle
        .write(ClientFrame::GameContext(Some(GameContext {
            world: "42-7".into(),
            age_ms: 10,
            name: "Alpha".into(),
            server: vec!["Beta".into()],
            party: None,
            nearby: None,
        })))
        .unwrap();
    assert!(matches!(
        next(&mut events).await,
        Event::Write(WriteResult::Written)
    ));
    handle.close();
    assert!(matches!(
        next(&mut events).await,
        Event::Closed(Failure::Local)
    ));
    let (handle, mut events, task) =
        Connection::start(Id(7), Some(format!("wss://{}", relay.addr)));
    let job = tokio::spawn(task);
    assert!(matches!(next(&mut events).await, Event::Opened));
    handle
        .write(ClientFrame::SignIn {
            code: "unissued".into(),
            code_verifier: "v".repeat(43).into(),
        })
        .unwrap();
    assert!(matches!(
        next(&mut events).await,
        Event::Write(WriteResult::Written)
    ));
    assert!(matches!(
        next(&mut events).await,
        Event::Frame(ServerFrame::AuthError(AuthErrorCode::Invalid))
    ));
    assert!(matches!(
        next(&mut events).await,
        Event::Closed(Failure::Remote(_))
    ));
    job.await.unwrap();
    relay.shutdown().await.unwrap();
}

#[test]
fn handshake_is_secure_and_identifies_release() {
    assert!(request("ws://localhost/").is_err());
    let req = request("wss://localhost").unwrap();
    assert_eq!(req.uri(), "wss://localhost/connect");
    assert_eq!(req.uri(), request("wss://localhost/").unwrap().uri());
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(req.headers()["x-textchat-mod-version"], version);
    assert_eq!(
        req.headers()["user-agent"],
        format!("Fallout 76 Overlay v{version}")
    );
}
