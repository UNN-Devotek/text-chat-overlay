use super::*;
use crate::{
    account::Credential,
    ids::{Channel, PlayerId},
    relay::wire::{AuthErrorCode, GameContext, OutgoingMessage},
};
use mock_relay::{Config, Message as MockMessage, MockRelay};
use tokio_tungstenite::tungstenite::http::StatusCode;

async fn next(rx: &mut mpsc::Receiver<Output>) -> Event {
    let output = timeout(Duration::from_secs(4), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.generation, Id(7));
    output.event
}

#[tokio::test]
async fn tls_rejection_auth_ping_echo_and_close() {
    let mut config = Config::new("a".repeat(16), "b".repeat(32));
    config.bind.set_port(0);
    config.simulate_peers = true;
    config.tls = Some((
        "../tests/relay/tls/localhost.pem".into(),
        "../tests/relay/tls/localhost.key".into(),
    ));
    let relay = MockRelay::start(config).await.unwrap();
    let url = Some(format!("wss://{}", relay.addr));
    relay
        .fail_handshakes(1, StatusCode::TOO_MANY_REQUESTS, 8)
        .await;
    let (_handle, mut events, task) = Connection::start(Id(7), url.clone());
    tokio::spawn(task);
    assert!(
        matches!(next(&mut events).await,Event::Closed(Failure::Http{status:429,retry_after:Some(d)}) if d==Duration::from_secs(8))
    );
    let mut observed = relay.observe();
    let (handle, mut events, task) = Connection::start(Id(7), url);
    let job = tokio::spawn(task);
    assert!(matches!(next(&mut events).await, Event::Opened));
    let t = relay.mint("Alpha", false);
    handle
        .write(ClientFrame::Auth {
            credential: Credential {
                id: PlayerId(t.id.try_into().unwrap()),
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
    let (id, _) = observed.recv().await.unwrap();
    for bytes in [vec![], vec![255, 0, 1]] {
        assert!(
            relay
                .push(id, MockMessage::Ping(bytes.clone().into()))
                .await
        );
        let (_, msg) = timeout(Duration::from_secs(3), observed.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(msg,MockMessage::Pong(b) if b==bytes));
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
    assert!(
        matches!(next(&mut events).await,Event::Frame(ServerFrame::GameContextState{world,channels}) if world=="42-7" && channels==[Channel::Server])
    );
    handle.close();
    assert!(matches!(
        next(&mut events).await,
        Event::Closed(Failure::Local)
    ));
    job.await.unwrap();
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
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(req.headers()["x-textchat-mod-version"], version);
    assert_eq!(
        req.headers()["user-agent"],
        format!("Fallout 76 Overlay v{version}")
    );
}
