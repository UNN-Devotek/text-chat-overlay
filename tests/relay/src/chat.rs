use crate::{
    CloseFrame, Config, Message, Rate,
    auth::{Auth, normalize_name, now, valid_name},
    context::{CHANNELS, Matches},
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
    pub game: bool,
    pub name: String,
    pub tx: Option<mpsc::Sender<Output>>,
    pub silent: Instant,
    pub pending_context: Option<Value>,
    pub expiry: u64,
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
    pub fn context_state(&mut self, world: &str, channels: &[u8]) {
        self.pending_context =
            Some(json!({"type":"gameContextState","world":world,"channels":channels}));
        self.flush_context();
    }
    fn flush_context(&mut self) {
        if self.silent <= Instant::now()
            && let Some(reply) = self.pending_context.take()
        {
            self.send(reply);
        }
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
            self.game,
            (now() + config.token_ttl_s * 1000).max(self.expiry + 1),
        );
        self.expiry = token.expires_at;
        self.send(json!({"type":"newAuthToken","token":token.token,"expires_at":token.expires_at}))
    }
}
#[derive(Default)]
pub struct Hub {
    pub early_frames: bool,
    pub auth: Auth,
    pub attempts: HashMap<std::net::IpAddr, Rate>,
    pub next: u64,
    pub failure: Option<(usize, StatusCode, u64)>,
    pub clients: HashMap<u64, Client>,
    pub matches: Matches,
    history: HashMap<u8, VecDeque<Value>>,
    bot: usize,
    last_bot: Option<Instant>,
}
fn row(channel: u8, sender: &str, text: &str) -> Value {
    json!({
        "type": "message", "timestamp": now(), "tag": null, "tag_color": null,
        "color": null, "sender": sender, "channel": channel, "message": text,
        "whisper_target": null, "has_mention": false
    })
}
fn personalize(mut frame: Value, name: &str) -> Value {
    frame["has_mention"] = Value::Bool(frame["message"].as_str().is_some_and(|text| {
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
fn whisper(sender: &str, peer: &str, text: &str) -> Value {
    let mut frame = row(8, sender, text);
    frame["whisper_target"] = json!(peer);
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
    pub fn playback(&self, name: &str, cursor: Option<i64>) -> Vec<Value> {
        let mut rows: Vec<_> = self
            .history
            .values()
            .flatten()
            .filter(|frame| frame["timestamp"].as_i64() > cursor)
            .map(|frame| personalize(frame.clone(), name))
            .collect();
        rows.sort_by_key(|frame| frame["timestamp"].as_u64());
        rows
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
        self.refresh(config.simulate_peers);
        for client in self.clients.values_mut() {
            client.flush_context()
        }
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
            0 => format!("@{} ready for the event?", player.name),
            1 => "Trading maps https://example.invalid/maps".into(),
            2 => "<b>Meet here</b> &amp; &lt;test&gt;".into(),
            _ => "Long text ".repeat(30),
        };
        let channel = [1, 3, 6][self.bot % 3];
        self.bot += 1;
        let mut frame = row(channel, "RelayBot", &text);
        frame["tag"] = json!("Test");
        frame["tag_color"] = json!("#ffcc00");
        frame["color"] = json!("66ccff");
        self.broadcast(channel, frame, config.history)
    }
    pub fn handle(&mut self, id: u64, frame: Value, config: &Config) {
        if !self
            .clients
            .get(&id)
            .is_some_and(|client| self.auth.accounts.contains_key(&client.account))
        {
            return;
        }
        self.refresh(config.simulate_peers);
        match frame["type"].as_str() {
            Some("gameContext") => {
                if let Some(context) = frame.get("context") {
                    self.update_context(id, context, config.simulate_peers)
                }
            }
            Some("message") => self.chat(id, frame, config),
            Some(_) => self.send(id, json!({"type":"error","code":"unsupportedMessage"})),
            None => {}
        }
    }
    fn chat(&mut self, id: u64, frame: Value, config: &Config) {
        let (Some(channel), Some(text), Some(target)) = (
            frame["channel"].as_u64().and_then(|n| u8::try_from(n).ok()),
            frame["message"].as_str(),
            frame.get("whisper_target"),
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
        let Some(sender) = self.clients.get(&id).map(|client| client.name.clone()) else {
            return;
        };
        if CHANNELS.contains(&channel)
            && !self.matches.peers.contains_key(&(id, channel))
            && !self
                .clients
                .keys()
                .any(|&connection| self.matches.reaches(id, channel, connection))
        {
            return;
        }
        if text.starts_with('/') {
            self.command(id, text, config);
            return;
        }
        if let Some(peer) = target.as_str() {
            let echo = whisper(&sender, peer, text);
            self.send(id, personalize(echo, &sender));
            for (&connection, client) in &mut self.clients {
                if connection != id && normalize_name(&client.name) == normalize_name(peer) {
                    client.send(personalize(whisper(&sender, &sender, text), &client.name))
                }
            }
            if config.bot_interval_s > 0 && normalize_name(peer) == "relaybot" {
                self.send(
                    id,
                    personalize(whisper("RelayBot", "RelayBot", text), &sender),
                )
            }
        } else if CHANNELS.contains(&channel) {
            for (&connection, client) in &mut self.clients {
                if connection == id || self.matches.reaches(id, channel, connection) {
                    client.send(personalize(row(channel, &sender, text), &client.name))
                }
            }
            if let Some(peer) = self.matches.peers.get(&(id, channel)) {
                self.send(id, personalize(row(channel, peer, text), &sender))
            }
        } else {
            self.broadcast(channel, row(channel, &sender, text), config.history)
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
            "error" => client.send(json!({"type":"error","code":"unsupportedMessage"})),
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
                whisper("RelayBot", "RelayBot", arg),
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
