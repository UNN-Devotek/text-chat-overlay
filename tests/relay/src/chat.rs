use crate::{
    CloseFrame, Config, Message, Rate,
    auth::{Auth, norm, now, valid},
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
    pub fn send(&mut self, v: Value) {
        self.queue(Output::Frame(Message::Text(v.to_string().into())));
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
    pub fn renew(&mut self, c: &Config) {
        let token = c.issue(
            self.account,
            &self.name,
            self.game,
            (now() + c.token_ttl_s * 1000).max(self.expiry + 1),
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
fn row(ch: u8, sender: &str, text: &str) -> Value {
    json!({
        "type": "message", "timestamp": now(), "tag": null, "tag_color": null,
        "color": null, "sender": sender, "channel": ch, "message": text,
        "whisper_target": null, "has_mention": false
    })
}
fn personalize(mut v: Value, name: &str) -> Value {
    v["has_mention"] = Value::Bool(v["message"].as_str().is_some_and(|text| {
        let mention = format!("@{}", norm(name));
        let lower = text.to_lowercase();
        lower.match_indices(&mention).any(|(offset, _)| {
            lower[offset + mention.len()..]
                .chars()
                .next()
                .is_none_or(|next| !next.is_alphanumeric() && !matches!(next, '_' | '-' | '.'))
        })
    }));
    v
}
fn whisper(sender: &str, peer: &str, text: &str) -> Value {
    let mut v = row(8, sender, text);
    v["whisper_target"] = json!(peer);
    v
}
impl Hub {
    pub fn push(&mut self, id: u64, frame: Message) -> bool {
        self.clients
            .get_mut(&id)
            .is_some_and(|c| c.queue(Output::Frame(frame)))
    }
    pub fn send(&mut self, id: u64, v: Value) {
        if let Some(c) = self.clients.get_mut(&id) {
            c.send(v)
        }
    }
    pub fn alert(&mut self, id: u64, text: &str) {
        if let Some(c) = self.clients.get_mut(&id) {
            c.alert(text)
        }
    }
    pub fn playback(&self, name: &str, cursor: Option<i64>) -> Vec<Value> {
        let mut rows: Vec<_> = self
            .history
            .values()
            .flatten()
            .filter(|v| v["timestamp"].as_i64() > cursor)
            .map(|v| personalize(v.clone(), name))
            .collect();
        rows.sort_by_key(|v| v["timestamp"].as_u64());
        rows
    }
    fn broadcast(&mut self, ch: u8, v: Value, limit: usize) {
        for c in self.clients.values_mut() {
            c.send(personalize(v.clone(), &c.name))
        }
        let h = self.history.entry(ch).or_default();
        h.push_back(v);
        if h.len() > limit {
            h.pop_front();
        }
    }
    pub fn tick(&mut self, c: &Config) {
        self.refresh(c.simulate_peers);
        for client in self.clients.values_mut() {
            client.flush_context()
        }
        if c.bot_interval_s == 0
            || self.last_bot.get_or_insert_with(Instant::now).elapsed()
                < Duration::from_secs(c.bot_interval_s)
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
        let ch = [1, 3, 6][self.bot % 3];
        self.bot += 1;
        let mut v = row(ch, "RelayBot", &text);
        v["tag"] = json!("Test");
        v["tag_color"] = json!("#ffcc00");
        v["color"] = json!("66ccff");
        self.broadcast(ch, v, c.history)
    }
    pub fn handle(&mut self, id: u64, v: Value, c: &Config) {
        if !self
            .clients
            .get(&id)
            .is_some_and(|client| self.auth.accounts.contains_key(&client.account))
        {
            return;
        }
        self.refresh(c.simulate_peers);
        match v["type"].as_str() {
            Some("gameContext") => {
                if let Some(x) = v.get("context") {
                    self.context(id, x, c.simulate_peers)
                }
            }
            Some("message") => self.chat(id, v, c),
            Some(_) => self.send(id, json!({"type":"error","code":"unsupportedMessage"})),
            None => {}
        }
    }
    fn chat(&mut self, id: u64, v: Value, c: &Config) {
        let (Some(ch), Some(text), Some(target)) = (
            v["channel"].as_u64().and_then(|n| u8::try_from(n).ok()),
            v["message"].as_str(),
            v.get("whisper_target"),
        ) else {
            return;
        };
        let limit = match ch {
            0 | 4 | 7 => 500,
            1 | 3 | 6 => 300,
            5 | 8 => 1000,
            _ => return,
        };
        if text.is_empty()
            || text.chars().count() > limit
            || if ch == 8 {
                !target.as_str().is_some_and(valid)
            } else {
                !target.is_null()
            }
        {
            return;
        }
        let Some(sender) = self.clients.get(&id).map(|p| p.name.clone()) else {
            return;
        };
        if CHANNELS.contains(&ch)
            && !self.matches.peers.contains_key(&(id, ch))
            && !self
                .clients
                .keys()
                .any(|&k| self.matches.reaches(id, ch, k))
        {
            return;
        }
        if text.starts_with('/') {
            self.command(id, text, c);
            return;
        }
        if let Some(peer) = target.as_str() {
            let echo = whisper(&sender, peer, text);
            self.send(id, personalize(echo, &sender));
            for (&k, p) in &mut self.clients {
                if k != id && norm(&p.name) == norm(peer) {
                    p.send(personalize(whisper(&sender, &sender, text), &p.name))
                }
            }
            if c.bot_interval_s > 0 && norm(peer) == "relaybot" {
                self.send(
                    id,
                    personalize(whisper("RelayBot", "RelayBot", text), &sender),
                )
            }
        } else if CHANNELS.contains(&ch) {
            for (&k, p) in &mut self.clients {
                if k == id || self.matches.reaches(id, ch, k) {
                    p.send(personalize(row(ch, &sender, text), &p.name))
                }
            }
            if let Some(peer) = self.matches.peers.get(&(id, ch)) {
                self.send(id, personalize(row(ch, peer, text), &sender))
            }
        } else {
            self.broadcast(ch, row(ch, &sender, text), c.history)
        }
    }
    fn command(&mut self, id: u64, text: &str, c: &Config) {
        let Some(p) = self.clients.get_mut(&id) else {
            return;
        };
        let Some(rest) = text.strip_prefix("/mock ") else {
            p.alert("Commands are not implemented");
            return;
        };
        let (cmd, arg) = rest.split_once(' ').unwrap_or((rest, ""));
        if cmd == "help" {
            p.alert("/mock close drop ping renew renew-bad expire invalid error malformed flood alert whisper silent");
            return;
        }
        p.alert(&format!("Mock: {cmd}"));
        match cmd {
            "close" => {
                if let Ok(n @ (1000..=1003 | 1007..=1014 | 3000..=4999)) = arg.parse() {
                    p.close(n)
                } else {
                    p.alert("Invalid close code")
                }
            }
            "drop" => {
                p.queue(Output::Drop);
            }
            "ping" => {
                p.queue(Output::Frame(Message::Ping(b"mock".as_slice().into())));
            }
            "renew" => p.renew(c),
            "renew-bad" => p.send(json!({"type":"newAuthToken","token":"","expires_at":-1})),
            "expire" | "invalid" => {
                p.send(
                    json!({"type":"authError","code":if cmd=="expire"{"expired"}else{"invalid"}}),
                );
                p.close(1008)
            }
            "error" => p.send(json!({"type":"error","code":"unsupportedMessage"})),
            "malformed" => {
                p.queue(Output::Frame(Message::Text("{".into())));
            }
            "flood" => {
                for i in 0..arg.parse::<usize>().unwrap_or(0).min(100) {
                    p.send(row(1, "RelayBot", &format!("Flood {i}")))
                }
            }
            "alert" => p.alert(arg),
            "whisper" => p.send(personalize(whisper("RelayBot", "RelayBot", arg), &p.name)),
            "silent" => {
                p.silent =
                    Instant::now() + Duration::from_secs(arg.parse::<u64>().unwrap_or(0).min(3600))
            }
            _ => p.alert("Unknown mock command"),
        }
    }
}
