use crate::{
    Message, Rate, Shared,
    auth::now,
    chat::{Client, Output},
};
use axum::extract::ws::WebSocket;
use futures_util::SinkExt;
use serde_json::{Value, json};
use tokio::{
    sync::{OwnedSemaphorePermit, mpsc},
    time::{Duration, Instant, sleep_until, timeout},
};

async fn write(ws: &mut WebSocket, msg: Message) -> bool {
    matches!(
        timeout(Duration::from_secs(2), ws.send(msg)).await,
        Ok(Ok(()))
    )
}
enum AuthFailure {
    Closed,
    Full,
    Rejected(&'static str),
}

async fn authenticate(
    ws: &mut WebSocket,
    server: &Shared,
    id: u64,
    tx: mpsc::Sender<Output>,
) -> Result<OwnedSemaphorePermit, AuthFailure> {
    let frame: Value = loop {
        let frame = ws
            .recv()
            .await
            .and_then(Result::ok)
            .ok_or(AuthFailure::Closed)?;
        let _observed = server.frames.send((id, frame.clone()));
        match frame {
            Message::Text(text) => {
                break serde_json::from_str(&text).map_err(|_| AuthFailure::Rejected("invalid"))?;
            }
            Message::Pong(_) => continue,
            Message::Close(_) => {
                let _flush = timeout(Duration::from_secs(2), ws.flush()).await;
                return Err(AuthFailure::Closed);
            }
            _ => return Err(AuthFailure::Rejected("invalid")),
        }
    };
    let mut hub = server.hub.lock().await;
    let active = server
        .slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| AuthFailure::Full)?;
    let login = hub
        .login(id, &server.config, &frame)
        .map_err(AuthFailure::Rejected)?;
    let account = hub
        .auth
        .accounts
        .get(&login.id)
        .ok_or(AuthFailure::Rejected("invalid"))?;
    let mut client = Client {
        account: login.id,
        name: account.name.clone(),
        game: account.game,
        tx: Some(tx),
        silent: Instant::now(),
        expiry: login.expires_at,
        refused: String::new(),
    };
    if let Some(token) = login.issued {
        client.send(
            json!({"type":"signedIn","token":token,"id":login.id,"expires_at":login.expires_at}),
        )
    }
    let early = std::mem::take(&mut hub.early_frames);
    if early {
        client.send(json!({"type":"config"}));
        client.renew(&server.config);
    }
    let rows = hub.playback(&client.name, frame["lastMsgGot"].as_i64());
    client.send(json!({"type":"connected","oldMsgs":rows}));
    if !early {
        client.send(json!({"type":"config"}));
    }
    hub.clients.insert(id, client);
    hub.matches.clear(id);
    hub.refresh(server.config.simulate_peers);
    Ok(active)
}
pub async fn run(mut ws: WebSocket, server: Shared, id: u64, pending: OwnedSemaphorePermit) {
    let (tx, mut rx) = mpsc::channel(128);
    let mut stop = server.stop.clone();
    let start = Instant::now();
    let result = tokio::select! {
        _ = stop.changed() => return,
        result = timeout(Duration::from_secs(15), authenticate(&mut ws, &server, id, tx)) => result
    };
    let _active = match result {
        Ok(Ok(slot)) => slot,
        Ok(Err(AuthFailure::Closed)) => return,
        failure => {
            if let Ok(Err(AuthFailure::Rejected(code))) = failure {
                write(
                    &mut ws,
                    Message::Text(json!({"type":"authError","code":code}).to_string().into()),
                )
                .await;
            }
            write(&mut ws, Message::Close(None)).await;
            return;
        }
    };
    drop(pending);
    let cfg = &server.config;
    let deadline = start + Duration::from_secs(cfg.session_s);
    let mut ping = start + Duration::from_secs(cfg.ping_s);
    let mut check = Instant::now();
    let mut rate = Rate::default();
    while !rx.is_closed() {
        tokio::select! {
            _ = stop.changed() => break,
            _ = sleep_until(deadline) => break,
            _ = sleep_until(ping) => {
                ping = Instant::now() + Duration::from_secs(cfg.ping_s);
                server.hub.lock().await.push(id, Message::Ping(Vec::new().into()));
            }
            _ = sleep_until(check) => {
                let mut hub = server.hub.lock().await;
                let Some(client) = hub.clients.get_mut(&id) else { break };
                if client.expiry <= now() + cfg.renew_before_s * 1000 && client.silent <= Instant::now() {
                    client.renew(cfg);
                }
                check = Instant::now() + Duration::from_millis(250);
            }
            out = rx.recv() => {
                let Some(Output::Frame(msg)) = out else { break };
                let close = matches!(msg, Message::Close(_));
                if !write(&mut ws, msg).await || close { break }
            }
            incoming = ws.recv() => {
                let Some(Ok(frame)) = incoming else { break };
                let _observed = server.frames.send((id, frame.clone()));
                match frame {
                    Message::Close(_) => {
                        let _flush = timeout(Duration::from_secs(2), ws.flush()).await;
                        break;
                    }
                    Message::Text(text) if rate.allow(cfg.rate_per_10s) => {
                        if let Ok(frame) = serde_json::from_str(&text) {
                            server.hub.lock().await.handle(id, frame, cfg);
                        }
                    }
                    Message::Ping(_) => break,
                    _ => {}
                }
            }
        }
    }
    let mut hub = server.hub.lock().await;
    hub.clients.remove(&id);
    hub.matches.clear(id);
    hub.refresh(cfg.simulate_peers);
    drop(hub);
    if *stop.borrow() || Instant::now() >= deadline {
        write(&mut ws, Message::Close(None)).await;
    }
}
