use futures_util::{SinkExt, StreamExt};
use mock_relay::{Config, MockRelay, Token};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{Duration, timeout},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;
fn config() -> Config {
    let mut c = Config::new("a".repeat(12), "k".repeat(32));
    c.bind.set_port(0);
    c.rate_per_10s = 100;
    c
}
async fn start() -> MockRelay {
    MockRelay::start(config()).await.unwrap()
}
fn request(relay: &MockRelay) -> axum::http::Request<()> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut request = format!("ws://{}/connect", relay.addr)
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("x-textchat-mod-version", "1.0".parse().unwrap());
    request
        .headers_mut()
        .insert("user-agent", "Test overlay".parse().unwrap());
    request
}
async fn socket(r: &MockRelay) -> Ws {
    connect_async(request(r)).await.unwrap().0
}
async fn send(w: &mut Ws, v: Value) {
    w.send(Message::Text(v.to_string().into())).await.unwrap()
}
async fn recv(w: &mut Ws) -> Value {
    let msg = timeout(Duration::from_secs(2), w.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_str(msg.to_text().unwrap()).unwrap()
}
async fn login(r: &MockRelay, t: &Token, last: Value) -> Ws {
    let mut w = socket(r).await;
    send(
        &mut w,
        json!({"type":"auth","id":t.id.to_string(),"token":t.token,"lastMsgGot":last}),
    )
    .await;
    w
}
async fn player(r: &MockRelay, name: &str) -> Ws {
    let mut w = login(r, &r.mint(name, false), Value::Null).await;
    assert_eq!(recv(&mut w).await["type"], "connected");
    assert_eq!(recv(&mut w).await["type"], "config");
    w
}
async fn chat(w: &mut Ws, ch: u8, text: &str) {
    send(
        w,
        json!({"type":"message","channel":ch,"message":text,"whisperTarget":null}),
    )
    .await
}
async fn barrier(w: &mut Ws) {
    send(w, json!({"type":"unsupported"})).await;
    assert_eq!(recv(w).await["code"], "unsupportedMessage")
}
#[tokio::test]
async fn auth_restart_and_renew() {
    let r = start().await;
    let mut bad = r.mint("A", false);
    bad.token.push('x');
    for (t, code) in [(bad, "invalid"), (r.mint("A", true), "expired")] {
        let mut w = login(&r, &t, Value::Null).await;
        assert_eq!(recv(&mut w).await, json!({"type":"authError","code":code}));
        assert!(matches!(w.next().await, Some(Ok(Message::Close(_)))))
    }
    let t = r.mint("A", false);
    let mut w = player(&r, "A").await;
    chat(&mut w, 1, "/mock renew").await;
    assert_eq!(recv(&mut w).await["channel"], 2);
    let v = recv(&mut w).await;
    assert_eq!(v["type"], "newAuthToken");
    r.shutdown().await.unwrap();
    let r = start().await;
    for token in [t.token, v["token"].as_str().unwrap().to_owned()] {
        let mut w = socket(&r).await;
        send(
            &mut w,
            json!({"type":"auth","id":t.id.to_string(),"token":token}),
        )
        .await;
        assert_eq!(recv(&mut w).await["type"], "connected")
    }
}
#[tokio::test]
async fn limits_echo_playback_and_cursor() {
    let mut c = config();
    c.history = 1;
    let r = MockRelay::start(c).await.unwrap();
    let mut a = player(&r, "A").await;
    for (ch, n) in [(1, 300), (3, 300), (5, 1000), (6, 300)] {
        chat(&mut a, ch, &"é".repeat(n + 1)).await;
        chat(&mut a, ch, &"é".repeat(n)).await;
        assert_eq!(recv(&mut a).await["message"], "é".repeat(n))
    }
    for ch in [0, 2, 4, 7, 8, 9] {
        chat(&mut a, ch, "ignored").await
    }
    assert_eq!(received(&mut a).await, [2, 2, 2]);
    chat(&mut a, 1, "hello @B").await;
    let v = recv(&mut a).await;
    assert_eq!(v["message"], "hello @B");
    assert_eq!(v["hasMention"], false);
    let t = r.mint("B", false);
    let mut b = login(&r, &t, Value::Null).await;
    let rows = recv(&mut b).await;
    let rows = rows["oldMsgs"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().any(|v| v["hasMention"] == true));
    let mut b = login(&r, &t, v["timestamp"].clone()).await;
    assert_eq!(recv(&mut b).await["oldMsgs"], json!([]))
}
#[tokio::test]
async fn whisper_and_commands_are_private() {
    let r = start().await;
    let mut a = player(&r, "A").await;
    let mut b = player(&r, "B").await;
    let mut c = player(&r, "C").await;
    send(
        &mut a,
        json!({"type":"message","channel":8,"whisperTarget":"B","message":"hi @b"}),
    )
    .await;
    let echo = recv(&mut a).await;
    assert_eq!(echo["whisperTarget"], "B");
    assert_eq!(echo["sender"], "A");
    let dm = recv(&mut b).await;
    assert_eq!(dm["whisperTarget"], "B");
    assert_eq!(dm["sender"], "A");
    assert_eq!(dm["hasMention"], true);
    for cmd in [
        "/mock help",
        "/other",
        "/mock whisper example",
        "/mock alert test",
        "/mock expire",
    ] {
        chat(&mut a, 1, cmd).await;
        assert_eq!(recv(&mut a).await["channel"], 2);
        match cmd {
            "/mock whisper example" => assert_eq!(recv(&mut a).await["whisperTarget"], "A"),
            "/mock alert test" => assert_eq!(recv(&mut a).await["message"], "test"),
            "/mock expire" => assert_eq!(recv(&mut a).await["code"], "expired"),
            _ => {}
        }
    }
    barrier(&mut b).await;
    barrier(&mut c).await
}

async fn http(r: &MockRelay, uri: &str, body: Option<&str>) -> String {
    forwarded_http(r, uri, body, "").await
}
async fn forwarded_http(r: &MockRelay, uri: &str, body: Option<&str>, extra: &str) -> String {
    let mut s = TcpStream::connect(r.addr).await.unwrap();
    let method = if body.is_some() { "POST" } else { "GET" };
    let body = body.unwrap_or_default();
    let req = format!(
        "{method} {uri} HTTP/1.1\r\nHost: localhost\r\n{extra}Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).await.unwrap();
    let mut response = String::new();
    s.read_to_string(&mut response).await.unwrap();
    response
}
fn uri(callback: &str) -> String {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let challenge =
        URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, &[b'x'; 43]));
    format!(
        "/signin?state=s%26t&code_challenge_method=S256&code_challenge={challenge}&redirect_uri={callback}"
    )
}
#[tokio::test]
async fn browser_exchange() {
    let r = start().await;
    let form = format!("name=A&access_code={}&action=signin", "a".repeat(12));
    for callback in [
        "http://localhost:4/callback",
        "http://127.0.0.1:0/callback",
        "http://127.0.0.1:4@elsewhere/callback",
        "http://127.0.0.1:4/callback%3Fx",
    ] {
        for body in [None, Some(form.as_str())] {
            assert!(
                http(&r, &uri(callback), body)
                    .await
                    .starts_with("HTTP/1.1 400")
            )
        }
    }
    let uri = uri("http://127.0.0.1:4/callback");
    assert!(http(&r, &uri, None).await.contains("Text Chat test server"));
    assert!(
        http(&r, &uri, Some("action=cancel"))
            .await
            .contains("error=access_denied&state=s%26t")
    );
    assert!(
        http(&r, &uri, Some("action=signin"))
            .await
            .starts_with("HTTP/1.1 403")
    );
    for verifier in ["y", "x"] {
        let response = http(&r, &uri, Some(&form)).await;
        let code = response
            .split_once("?code=")
            .unwrap()
            .1
            .split_once("&state=s%26t")
            .unwrap()
            .0;
        for attempt in 0..2 {
            let mut w = socket(&r).await;
            send(&mut w,json!({"type":"signIn","code":code,"code_verifier":if attempt==0{verifier}else{"x"}.repeat(43)})).await;
            let v = recv(&mut w).await;
            if verifier == "x" && attempt == 0 {
                assert_eq!(v["type"], "signedIn");
                assert_eq!(recv(&mut w).await["type"], "connected")
            } else {
                assert_eq!(v["code"], "invalid")
            }
        }
    }
}
/// The channels of all rows that arrive before the relay handled every earlier frame.
async fn received(w: &mut Ws) -> Vec<u64> {
    send(w, json!({"type":"unsupported"})).await;
    let mut channels = Vec::new();
    loop {
        let frame = recv(w).await;
        if frame["code"] == "unsupportedMessage" {
            return channels;
        }
        channels.push(frame["channel"].as_u64().unwrap())
    }
}
async fn join(w: &mut Ws, server: u64) {
    send(w, json!({"type":"joinServer","serverId":server})).await
}
async fn near(w: &mut Ws, ch: u8, names: Value) {
    let key = if ch == 0 {
        "nearbyPlayers"
    } else {
        "partyMembers"
    };
    send(
        w,
        json!({"type":"message","channel":ch,"message":"test","whisperTarget":null,key:names}),
    )
    .await
}
#[tokio::test]
async fn server_chat_reaches_the_joined_server_and_listed_players() {
    let r = start().await;
    let mut a = player(&r, "A").await;
    let mut b = player(&r, "B").await;
    let mut c = player(&r, "C").await;
    chat(&mut a, 7, "test").await;
    assert_eq!(received(&mut a).await, [2]);
    join(&mut a, u64::MAX).await;
    chat(&mut a, 7, "test").await;
    assert_eq!(received(&mut a).await, [7]);
    join(&mut b, u64::MAX).await;
    join(&mut c, 1).await;
    barrier(&mut c).await;
    barrier(&mut b).await;
    chat(&mut a, 7, "test").await;
    assert_eq!(received(&mut a).await, [7]);
    assert_eq!(received(&mut b).await, [7]);
    assert!(received(&mut c).await.is_empty());
    let list = json!({"type":"serverList","isWanted":false,"players":[" c "]});
    send(&mut a, list).await;
    chat(&mut a, 7, "test").await;
    assert_eq!(received(&mut a).await, [7]);
    assert_eq!(received(&mut c).await, [7])
}
#[tokio::test]
async fn local_and_party_reach_the_names_of_the_message() {
    let r = start().await;
    let mut a = player(&r, "A").await;
    let mut b = player(&r, "B").await;
    for (ch, names, echo, delivered) in [
        (0, json!(["b"]), 0, true),
        (0, json!(["Offline"]), 2, false),
        (4, json!(["A", "B"]), 4, true),
        (4, json!(["B"]), 2, false),
        (4, Value::Null, 2, false),
    ] {
        near(&mut a, ch, names).await;
        assert_eq!(received(&mut a).await, [echo]);
        assert_eq!(received(&mut b).await.len(), usize::from(delivered))
    }
}

#[tokio::test]
async fn each_connection_of_an_account_receives_its_messages() {
    let r = start().await;
    let mut game = player(&r, "A").await;
    let mut overlay = player(&r, "A").await;
    let mut b = player(&r, "B").await;
    join(&mut overlay, 1).await;
    chat(&mut overlay, 7, "server").await;
    send(
        &mut overlay,
        json!({"type":"message","channel":8,"whisperTarget":"B","message":"private"}),
    )
    .await;
    assert_eq!(received(&mut overlay).await, [7, 8]);
    assert_eq!(received(&mut game).await, [7, 8]);
    assert_eq!(received(&mut b).await, [8])
}

#[tokio::test]
async fn peers_and_bot() {
    let mut cfg = config();
    cfg.simulate_peers = true;
    cfg.bot_interval_s = 60;
    let r = MockRelay::start(cfg).await.unwrap();
    let mut w = player(&r, "A").await;
    let list = json!({"type":"serverList","isWanted":false,"players":["D","E"]});
    send(&mut w, list).await;
    for (ch, names, name) in [
        (0, json!(["B"]), "B"),
        (4, json!(["A", "C"]), "C"),
        (7, Value::Null, "D"),
    ] {
        near(&mut w, ch, names).await;
        assert_eq!(recv(&mut w).await["sender"], "A");
        assert_eq!(recv(&mut w).await["sender"], name)
    }
    send(
        &mut w,
        json!({"type":"message","channel":8,"whisperTarget":"RelayBot","message":"test"}),
    )
    .await;
    assert_eq!(recv(&mut w).await["sender"], "A");
    assert_eq!(recv(&mut w).await["sender"], "RelayBot")
}

#[tokio::test]
async fn controls_and_rate_limit() {
    let mut cfg = config();
    cfg.rate_per_10s = 1;
    let r = MockRelay::start(cfg).await.unwrap();
    r.fail_handshakes(1, axum::http::StatusCode::TOO_MANY_REQUESTS, 7)
        .await;
    let Err(tokio_tungstenite::tungstenite::Error::Http(response)) =
        connect_async(request(&r)).await
    else {
        panic!("expected rejection")
    };
    assert_eq!(response.status(), 429);
    assert_eq!(response.headers()["retry-after"], "7");
    let mut frames = r.observe();
    let mut a = player(&r, "A").await;
    let (id, _) = frames.recv().await.unwrap();
    chat(&mut a, 1, "one").await;
    chat(&mut a, 1, "two").await;
    assert_eq!(recv(&mut a).await["message"], "one");
    for expected in ["one", "two"] {
        let (n, mock_relay::Message::Text(text)) = frames.recv().await.unwrap() else {
            panic!("expected text")
        };
        assert_eq!(n, id);
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap()["message"],
            expected
        )
    }
    assert!(
        r.push(id, mock_relay::Message::Binary(vec![1, 2].into()))
            .await
    );
    assert_eq!(
        a.next().await.unwrap().unwrap(),
        Message::Binary(vec![1, 2].into())
    )
}

#[tokio::test]
async fn automatic_renewal() {
    let mut cfg = config();
    cfg.token_ttl_s = 2;
    cfg.renew_before_s = 1;
    let r = MockRelay::start(cfg).await.unwrap();
    let mut w = player(&r, "A").await;
    assert_eq!(recv(&mut w).await["type"], "newAuthToken")
}

#[tokio::test]
async fn local_tls_trusts_test_ca_for_both_loopback_names() {
    use rustls::{
        ClientConfig, RootCertStore,
        pki_types::{CertificateDer, pem::PemObject},
    };
    use tokio_rustls::TlsConnector;
    let mut cfg = config();
    cfg.tls = Some(("tls/localhost.pem".into(), "tls/localhost.key".into()));
    let relay = MockRelay::start(cfg).await.unwrap();
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from_pem_file("tls/ca.pem").unwrap())
        .unwrap();
    #[allow(deprecated)] // Use the same ring provider as the server.
    let client =
        ClientConfig::builder_with_provider(rustls::crypto::ring::default_provider().into())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
    let tls = TlsConnector::from(std::sync::Arc::new(client));
    for name in ["localhost", "127.0.0.1"] {
        let stream = TcpStream::connect(relay.addr).await.unwrap();
        let mut io = tls.connect(name.try_into().unwrap(), stream).await.unwrap();
        io.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut response = String::new();
        io.read_to_string(&mut response).await.unwrap();
        assert!(response.ends_with("\r\n\r\nok"));
    }
}

#[tokio::test]
async fn upgrade_requires_application_headers() {
    let relay = start().await;
    for header in ["user-agent", "x-textchat-mod-version"] {
        for empty in [true, false] {
            let mut req = request(&relay);
            req.headers_mut().remove(header);
            if empty {
                req.headers_mut().insert(header, "".parse().unwrap());
            }
            let Err(tokio_tungstenite::tungstenite::Error::Http(response)) =
                connect_async(req).await
            else {
                panic!("expected rejection")
            };
            assert_eq!(response.status(), 400);
        }
    }
}
#[tokio::test]
async fn early_frames_and_close_handshake() {
    let relay = start().await;
    relay.early_config_and_renewal().await;
    let mut ws = login(&relay, &relay.mint("A", false), Value::Null).await;
    for kind in ["config", "newAuthToken", "connected"] {
        assert_eq!(recv(&mut ws).await["type"], kind)
    }
    ws.close(None).await.unwrap();
    assert!(matches!(ws.next().await, Some(Ok(Message::Close(_)))));
}
#[tokio::test]
async fn timeout_closes_without_rejecting_credentials() {
    let relay = start().await;
    let mut ws = socket(&relay).await;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(16)).await;
    tokio::time::resume();
    assert!(matches!(
        timeout(Duration::from_secs(2), ws.next()).await.unwrap(),
        Some(Ok(Message::Close(_)))
    ));
}

#[tokio::test]
async fn pending_pool_is_separate() {
    let mut cfg = config();
    cfg.max_connections = 2;
    let relay = MockRelay::start(cfg).await.unwrap();
    let mut active = player(&relay, "A").await;
    let mut pending = socket(&relay).await;
    let Err(tokio_tungstenite::tungstenite::Error::Http(response)) =
        connect_async(request(&relay)).await
    else {
        panic!("expected full pending pool")
    };
    assert_eq!(response.status(), 503);
    barrier(&mut active).await;
    pending.close(None).await.unwrap();
    assert!(matches!(pending.next().await, Some(Ok(Message::Close(_)))));
    let mut second = player(&relay, "B").await;
    barrier(&mut second).await;
    let _pending = socket(&relay).await;
}

#[tokio::test]
async fn sign_in_limit_uses_last_forwarded_address() {
    let relay = start().await;
    let path = uri("http://127.0.0.1:4/callback");
    for i in 0..32 {
        let last = if i == 31 { 2 } else { 1 };
        let header = format!("X-Forwarded-For: 192.0.2.{i}, 198.51.100.{last}\r\n");
        let response = forwarded_http(&relay, &path, Some("action=signin"), &header).await;
        assert!(response.starts_with(if i == 30 {
            "HTTP/1.1 429"
        } else {
            "HTTP/1.1 403"
        }))
    }
}

#[tokio::test]
async fn mention_requires_a_complete_name() {
    let relay = start().await;
    let mut ws = player(&relay, "Ann").await;
    for (text, expected) in [("@Anne @Ann_2 @Ann-x @Ann.y", false), ("@Anne @ANN!", true)] {
        chat(&mut ws, 1, text).await;
        assert_eq!(recv(&mut ws).await["hasMention"], expected);
    }
}
