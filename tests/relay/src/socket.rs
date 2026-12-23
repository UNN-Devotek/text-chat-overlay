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
    s: &Shared,
    id: u64,
    tx: mpsc::Sender<Output>,
) -> Result<OwnedSemaphorePermit, AuthFailure> {
    let v: Value = loop {
        let frame = ws
            .recv()
            .await
            .and_then(Result::ok)
            .ok_or(AuthFailure::Closed)?;
        let _observed = s.frames.send((id, frame.clone()));
        match frame {
            Message::Text(text) => {
                break serde_json::from_str(&text).map_err(|_| AuthFailure::Rejected("invalid"))?;
            }
            Message::Ping(_) | Message::Pong(_) => continue,
            Message::Close(_) => {
                let _flush = timeout(Duration::from_secs(2), ws.flush()).await;
                return Err(AuthFailure::Closed);
            }
            _ => return Err(AuthFailure::Rejected("invalid")),
        }
    };
    let mut hub = s.hub.lock().await;
    let active = s
        .slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| AuthFailure::Full)?;
    let login = hub
        .login(id, &s.config, &v)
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
        pending_context: None,
        expiry: login.expires_at,
    };
    if let Some(token) = login.issued {
        client.send(
            json!({"type":"signedIn","token":token,"id":login.id,"expires_at":login.expires_at}),
        )
    }
    let early = std::mem::take(&mut hub.early_frames);
    if early {
        client.send(json!({"type":"config"}));
        client.renew(&s.config);
    }
    let rows = hub.playback(&client.name, v["lastMsgGot"].as_i64());
    client.send(json!({"type":"connected","oldMsgs":rows}));
    if !early {
        client.send(json!({"type":"config"}));
    }
    hub.clients.insert(id, client);
    hub.matches.clear(id);
    hub.refresh(s.config.simulate_peers);
    Ok(active)
}
pub async fn run(mut ws: WebSocket, s: Shared, id: u64, pending: OwnedSemaphorePermit) {
    let (tx, mut rx) = mpsc::channel(128);
    let mut stop = s.stop.clone();
    let start = Instant::now();
    let result = tokio::select! {
        _ = stop.changed() => return,
        result = timeout(Duration::from_secs(15), authenticate(&mut ws, &s, id, tx)) => result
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
    let cfg = &s.config;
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
                s.hub.lock().await.push(id, Message::Ping(Vec::new().into()));
            }
            _ = sleep_until(check) => {
                let mut hub = s.hub.lock().await;
                let Some(p) = hub.clients.get_mut(&id) else { break };
                if p.expiry <= now() + cfg.renew_before_s * 1000 && p.silent <= Instant::now() {
                    p.renew(cfg);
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
                let _observed = s.frames.send((id, frame.clone()));
                match frame {
                    Message::Close(_) => {
                        let _flush = timeout(Duration::from_secs(2), ws.flush()).await;
                        break;
                    }
                    Message::Text(text) if rate.allow(cfg.rate_per_10s) => {
                        if let Ok(v) = serde_json::from_str(&text) {
                            s.hub.lock().await.handle(id, v, cfg);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let mut hub = s.hub.lock().await;
    hub.clients.remove(&id);
    hub.matches.clear(id);
    hub.refresh(cfg.simulate_peers);
    drop(hub);
    if *stop.borrow() || Instant::now() >= deadline {
        write(&mut ws, Message::Close(None)).await;
    }
}
