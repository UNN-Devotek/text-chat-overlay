use crate::{
    CloseFrame, Config, Message, Rate,
    auth::{Grant, normalize_name, now, valid_name},
};
use axum::http::StatusCode;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use tokio::{
    sync::mpsc,
    time::{Duration, Instant},
};

pub enum Output {
    Frame(Message),
    Drop,
}
pub struct Client {
    pub account: u64,
    pub name: String,
    pub tx: Option<mpsc::Sender<Output>>,
    pub silent: Instant,
    pub expiry: u64,
    pub server: Option<u64>,
    pub players: Vec<String>,
}
impl Client {
    pub fn queue(&mut self, out: Output) -> bool {
        if self.silent > Instant::now() {
            return false;
        }
        if self.tx.as_ref().is_some_and(|tx| tx.try_send(out).is_ok()) {
            true
        } else {
            self.tx = None;
            false
        }
    }
    pub fn send(&mut self, frame: Value) {
        self.queue(Output::Frame(Message::Text(frame.to_string().into())));
    }
    pub fn close(&mut self, code: u16) {
        self.queue(Output::Frame(Message::Close(Some(CloseFrame {
            code,
            reason: "".into(),
        }))));
    }
    pub fn alert(&mut self, text: &str) {
        self.send(personalize(row(2, "System", text), &self.name))
    }
    pub fn renew(&mut self, config: &Config) {
        let token = config.issue(
            self.account,
            &self.name,
            (now() + config.token_ttl_s * 1000).max(self.expiry + 1),
        );
        self.expiry = token.expires_at;
        self.send(json!({"type":"newAuthToken","token":token.token,"expires_at":token.expires_at}))
    }
}
#[derive(Default)]
pub struct Hub {
    pub early_frames: bool,
    pub grants: HashMap<String, Grant>,
    pub attempts: HashMap<std::net::IpAddr, Rate>,
    pub next: u64,
    pub failure: Option<(usize, StatusCode, u64)>,
    pub clients: HashMap<u64, Client>,
    history: HashMap<u8, VecDeque<Value>>,
    bot: usize,
    last_bot: Option<Instant>,
}
fn row(channel: u8, sender: &str, text: &str) -> Value {
    json!({
        "type": "message", "timestamp": now(), "tag": null, "tagColor": null,
        "color": null, "msgColor": null, "sender": sender, "channel": channel, "message": text,
        "whisperTarget": null, "hasMention": false
    })
}
fn personalize(mut frame: Value, name: &str) -> Value {
    frame["hasMention"] = Value::Bool(frame["message"].as_str().is_some_and(|text| {
        let mention = format!("@{}", normalize_name(name));
        let lower = text.to_lowercase();
        lower.match_indices(&mention).any(|(offset, _)| {
            lower[offset + mention.len()..]
                .chars()
                .next()
                .is_none_or(|next| !next.is_alphanumeric() && !matches!(next, '_' | '-' | '.'))
        })
    }));
    frame
}
fn names(list: &Value) -> Vec<String> {
    let names = list.as_array().into_iter().flatten();
    names
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect()
}
fn listed(names: &[String], name: &str) -> bool {
    names
        .iter()
        .any(|entry| normalize_name(entry) == normalize_name(name))
}
fn whisper(sender: &str, target: &str, text: &str) -> Value {
    let mut frame = row(8, sender, text);
    frame["whisperTarget"] = json!(target);
    frame
}
impl Hub {
    pub fn push(&mut self, id: u64, frame: Message) -> bool {
        self.clients
            .get_mut(&id)
            .is_some_and(|client| client.queue(Output::Frame(frame)))
    }
    pub fn send(&mut self, id: u64, frame: Value) {
        if let Some(client) = self.clients.get_mut(&id) {
            client.send(frame)
        }
    }
    pub fn alert(&mut self, id: u64, text: &str) {
        if let Some(client) = self.clients.get_mut(&id) {
            client.alert(text)
        }
    }
    pub fn playback(&self, name: &str, cursor: Option<i64>) -> String {
        // Keep the newest rows that fit in the overlay's WebSocket receive limit.
        const LIMIT: usize = 4 * 1024 * 1024;
        const HEAD: &str = r#"{"type":"connected","oldMsgs":["#;
        const TAIL: &str = "]}";
        let mut rows: Vec<_> = self
            .history
            .values()
            .flatten()
            .filter(|frame| frame["timestamp"].as_i64() > cursor)
            .collect();
        rows.sort_by_key(|frame| frame["timestamp"].as_u64());
        let mut parts = Vec::new();
        let mut size = HEAD.len() + TAIL.len();
        for row in rows.into_iter().rev() {
            let row = personalize(row.clone(), name).to_string();
            let bytes = row.len() + usize::from(!parts.is_empty());
            if size + bytes > LIMIT {
                break;
            }
            size += bytes;
            parts.push(row);
        }
        let mut playback = String::with_capacity(size);
        playback.push_str(HEAD);
        for (index, row) in parts.into_iter().rev().enumerate() {
            if index != 0 {
                playback.push(',');
            }
            playback.push_str(&row);
        }
        playback.push_str(TAIL);
        playback
    }
    fn broadcast(&mut self, channel: u8, frame: Value, limit: usize) {
        for client in self.clients.values_mut() {
            client.send(personalize(frame.clone(), &client.name))
        }
        let history = self.history.entry(channel).or_default();
        history.push_back(frame);
        if history.len() > limit {
            history.pop_front();
        }
    }
    pub fn tick(&mut self, config: &Config) {
        if config.bot_interval_s == 0
            || self.last_bot.get_or_insert_with(Instant::now).elapsed()
                < Duration::from_secs(config.bot_interval_s)
        {
            return;
        }
        self.last_bot = Some(Instant::now());
        let Some(player) = self.clients.values().next() else {
            return;
        };
        let text = match self.bot % 4 {
            0 => format!(
                "<font color='#[[MENTION_COLOR]]'>@{}</font> ready for the event?",
                player.name
            ),
            1 => "Trading maps https://example.invalid/maps".into(),
            2 => {
                "<b>Meet</b> <i>here</i> <u>now</u> &amp; <font color='#50C878'>&lt;test&gt;</font>"
                    .into()
            }
            _ => "Long text ".repeat(30),
        };
        let channel = [1, 3, 6][self.bot % 3];
        self.bot += 1;
        let mut frame = row(channel, "RelayBot", &text);
        frame["tag"] = json!("[Test]");
        frame["tagColor"] = json!("#ffcc00");
        frame["color"] = json!("66ccff");
        self.broadcast(channel, frame, config.history)
    }
    pub fn handle(&mut self, id: u64, frame: Value, config: &Config) {
        let Some(client) = self.clients.get_mut(&id) else {
            return;
        };
        match frame["type"].as_str() {
            Some("joinServer") => client.server = frame["serverId"].as_u64().or(client.server),
            Some("serverList") => client.players = names(&frame["players"]),
            Some("message") => self.chat(id, frame, config),
            Some(_) => self.send(id, json!({"type":"error","code":"unsupportedMessage"})),
            None => {}
        }
    }
    fn chat(&mut self, id: u64, frame: Value, config: &Config) {
        let (Some(channel), Some(text), Some(target)) = (
            frame["channel"].as_u64().and_then(|n| u8::try_from(n).ok()),
            frame["message"].as_str(),
            frame.get("whisperTarget"),
        ) else {
            return;
        };
        let limit = match channel {
            0 | 4 | 7 => 500,
            1 | 3 | 6 => 300,
            5 | 8 => 1000,
            _ => return,
        };
        if text.is_empty()
            || text.chars().count() > limit
            || if channel == 8 {
                !target.as_str().is_some_and(valid_name)
            } else {
                !target.is_null()
            }
        {
            return;
        }
        let Some((account, sender)) = self
            .clients
            .get(&id)
            .map(|client| (client.account, client.name.clone()))
        else {
            return;
        };
        if text.starts_with('/') {
            self.command(id, text, config);
            return;
        }
        if let Some(peer) = target.as_str() {
            for client in self.clients.values_mut() {
                if client.account == account || normalize_name(&client.name) == normalize_name(peer)
                {
                    client.send(personalize(whisper(&sender, peer, text), &client.name))
                }
            }
            if config.bot_interval_s > 0 && normalize_name(peer) == "relaybot" {
                self.send(id, personalize(whisper("RelayBot", &sender, text), &sender))
            }
        } else if matches!(channel, 0 | 4 | 7) {
            self.game_chat(id, channel, &frame, config.simulate_peers)
        } else {
            self.broadcast(channel, row(channel, &sender, text), config.history)
        }
    }
    fn game_chat(&mut self, id: u64, channel: u8, frame: &Value, simulate: bool) {
        let Some(client) = self.clients.get(&id) else {
            return;
        };
        let (account, sender) = (client.account, client.name.clone());
        let server = client.server.filter(|_| channel == 7);
        let mut players = match channel {
            0 => names(&frame["nearbyPlayers"]),
            4 => names(&frame["partyMembers"]),
            _ => client.players.clone(),
        };
        // The Dev relay ignores a party without the sender.
        if channel == 4 && !listed(&players, &sender) {
            players.clear()
        }
        let hears = |other: &Client| {
            (server.is_some() && other.server == server) || listed(&players, &other.name)
        };
        let online = |name: &str| {
            let mut clients = self.clients.values();
            clients.any(|other| normalize_name(&other.name) == normalize_name(name))
        };
        let peer = players
            .iter()
            .find(|name| simulate && !online(name))
            .cloned();
        let heard = self
            .clients
            .values()
            .any(|other| other.account != account && hears(other));
        if !heard && server.is_none() && peer.is_none() {
            self.alert(id, "No one is around to hear you.");
            return;
        }
        let text = frame["message"].as_str().unwrap_or_default();
        for client in self.clients.values_mut() {
            if client.account == account || hears(client) {
                client.send(personalize(row(channel, &sender, text), &client.name))
            }
        }
        if let Some(peer) = peer {
            self.send(id, personalize(row(channel, &peer, text), &sender))
        }
    }
    fn command(&mut self, id: u64, text: &str, config: &Config) {
        let Some(client) = self.clients.get_mut(&id) else {
            return;
        };
        let Some(rest) = text.strip_prefix("/mock ") else {
            client.alert("Commands are not implemented");
            return;
        };
        let (cmd, arg) = rest.split_once(' ').unwrap_or((rest, ""));
        if cmd == "help" {
            client.alert("/mock close drop ping renew renew-bad expire invalid error malformed flood alert whisper silent");
            return;
        }
        client.alert(&format!("Mock: {cmd}"));
        match cmd {
            "close" => {
                if let Ok(n @ (1000..=1003 | 1007..=1014 | 3000..=4999)) = arg.parse() {
                    client.close(n)
                } else {
                    client.alert("Invalid close code")
                }
            }
            "drop" => {
                client.queue(Output::Drop);
            }
            "ping" => {
                client.queue(Output::Frame(Message::Ping(b"mock".as_slice().into())));
            }
            "renew" => client.renew(config),
            "renew-bad" => client.send(json!({"type":"newAuthToken","token":"","expires_at":-1})),
            "expire" | "invalid" => {
                client.send(
                    json!({"type":"authError","code":if cmd=="expire"{"expired"}else{"invalid"}}),
                );
                client.close(1008)
            }
            "error" => client.send(json!({"type":"error","code":"mock"})),
            "malformed" => {
                client.queue(Output::Frame(Message::Text("{".into())));
            }
            "flood" => {
                for i in 0..arg.parse::<usize>().unwrap_or(0).min(100) {
                    client.send(row(1, "RelayBot", &format!("Flood {i}")))
                }
            }
            "alert" => client.alert(arg),
            "whisper" => client.send(personalize(
                whisper("RelayBot", &client.name, arg),
                &client.name,
            )),
            "silent" => {
                client.silent =
                    Instant::now() + Duration::from_secs(arg.parse::<u64>().unwrap_or(0).min(3600))
            }
            _ => client.alert("Unknown mock command"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connected_playback_fits_the_overlays_inbound_limit() {
        let mut hub = Hub::default();
        let body = "\u{0}".repeat(1000);
        for timestamp in 1..=1000 {
            let mut message = row(5, "Sender", &body);
            message["timestamp"] = json!(timestamp);
            hub.broadcast(5, message, 1000);
        }
        let playback = hub.playback("Viewer", None);
        assert!(playback.len() <= 4 * 1024 * 1024);
        let frame: Value = serde_json::from_str(&playback).unwrap();
        let rows = frame["oldMsgs"].as_array().unwrap();
        assert!(rows[0]["timestamp"].as_u64().unwrap() > 1);
        assert_eq!(rows.last().unwrap()["timestamp"], json!(1000));
        assert!(
            rows.windows(2)
                .all(|pair| pair[0]["timestamp"].as_u64().unwrap() + 1
                    == pair[1]["timestamp"].as_u64().unwrap())
        );
    }
}
