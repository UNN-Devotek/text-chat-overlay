use crate::{
    auth::{normalize_name, valid_name},
    chat::Hub,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use tokio::time::{Duration, Instant};

pub const CHANNELS: [u8; 3] = [0, 4, 7];
#[derive(Deserialize)]
struct Sample {
    world: String,
    #[serde(rename = "ageMs")]
    age: f64,
    name: String,
    server: Vec<String>,
    party: Option<Vec<String>>,
    nearby: Option<Vec<String>>,
}
pub struct Context {
    world: String,
    expires: Instant,
    name: String,
    lists: [Option<HashSet<String>>; 3],
    first: [Option<String>; 3],
}
impl Context {
    fn parse(value: &Value) -> Option<(Self, String)> {
        let sample: Sample = serde_json::from_value(value.clone()).ok()?;
        if !valid_name(&sample.name)
            || sample.world.is_empty()
            || sample.world.len() > 64
            || !sample
                .world
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || !(0.0..=60000.0).contains(&sample.age)
        {
            return None;
        }
        let lists = [sample.nearby, sample.party, Some(sample.server)];
        if lists
            .iter()
            .flatten()
            .any(|list| list.len() > 24 || list.iter().any(|n| !valid_name(n)))
        {
            return None;
        }
        Some((
            Self {
                world: sample.world,
                expires: Instant::now()
                    + Duration::from_secs_f64((30.0 - sample.age / 1000.0).max(0.0)),
                name: normalize_name(&sample.name),
                first: lists.each_ref().map(|list| list.as_ref()?.first().cloned()),
                lists: lists.map(|list| {
                    list.map(|names| names.iter().map(|name| normalize_name(name)).collect())
                }),
            },
            sample.name.trim().to_owned(),
        ))
    }
    fn lists(&self, index: usize, name: &str) -> bool {
        self.lists[index]
            .as_ref()
            .is_some_and(|names| names.contains(name))
    }
}
type Edge = (u64, u64, usize);
#[derive(Default)]
pub struct Matches {
    contexts: HashMap<u64, Context>,
    edges: HashMap<Edge, Option<Instant>>,
    reachable: HashMap<(u64, u8), HashSet<u64>>,
    pub peers: HashMap<(u64, u8), String>,
    next: Option<Instant>,
    dirty: bool,
}
impl Matches {
    pub fn clear(&mut self, id: u64) {
        self.contexts.remove(&id);
        self.edges
            .retain(|&(left_id, right_id, _), _| left_id != id && right_id != id);
        self.dirty = true;
    }
    /// The context of the connection has the list of the channel.
    pub fn lists(&self, id: u64, channel: u8) -> bool {
        self.contexts.get(&id).is_some_and(|context| {
            CHANNELS
                .iter()
                .zip(&context.lists)
                .any(|(&listed, names)| listed == channel && names.is_some())
        })
    }
    pub fn reaches(&self, id: u64, channel: u8, other: u64) -> bool {
        self.reachable
            .get(&(id, channel))
            .is_some_and(|set| set.contains(&other))
    }
    fn update_edges(&mut self, now: Instant) {
        let mut edges = HashMap::new();
        for (&left_id, left) in &self.contexts {
            for (&right_id, right) in &self.contexts {
                if right_id <= left_id || left.name == right.name {
                    continue;
                }
                for index in 0..3 {
                    if left.lists[index].is_none() || right.lists[index].is_none() {
                        continue;
                    }
                    let key = (left_id, right_id, index);
                    if left.lists(index, &right.name) && right.lists(index, &left.name) {
                        edges.insert(key, None);
                    } else if index != 0
                        && let Some(old) = self.edges.get(&key)
                    {
                        let until = old.unwrap_or(now + Duration::from_secs(10));
                        if until > now {
                            edges.insert(key, Some(until));
                        }
                    }
                }
            }
        }
        self.edges = edges;
        self.next = self
            .contexts
            .values()
            .map(|left| left.expires)
            .chain(self.edges.values().flatten().copied())
            .min();
    }
    fn routes(&mut self, simulate: bool, online: &HashSet<String>) {
        self.reachable.clear();
        self.peers.clear();
        for (index, channel) in CHANNELS.into_iter().enumerate() {
            let mut direct: HashMap<u64, Vec<u64>> = HashMap::new();
            for &(left_id, right_id, list_index) in self.edges.keys() {
                if list_index == index {
                    direct.entry(left_id).or_default().push(right_id);
                    direct.entry(right_id).or_default().push(left_id);
                }
            }
            for (&id, context) in &self.contexts {
                let mut pending = direct.get(&id).cloned().unwrap_or_default();
                let mut seen = HashSet::new();
                while let Some(peer) = pending.pop() {
                    if peer != id
                        && seen.insert(peer)
                        && channel != 0
                        && let Some(next) = direct.get(&peer)
                    {
                        pending.extend(next)
                    }
                }
                if !seen.is_empty() {
                    self.reachable.insert((id, channel), seen);
                }
                if simulate
                    && let Some(name) = &context.first[index]
                    && !online.contains(&normalize_name(name))
                {
                    self.peers.insert((id, channel), name.clone());
                }
            }
        }
    }
}
impl Hub {
    pub fn refresh(&mut self, simulate: bool) {
        let now = Instant::now();
        let matches = &mut self.matches;
        if !matches.dirty && matches.next.is_none_or(|t| t > now) {
            return;
        }
        matches.dirty = false;
        matches.contexts.retain(|_, context| context.expires > now);
        matches.update_edges(now);
        let online = self
            .clients
            .values()
            .map(|client| normalize_name(&client.name))
            .collect();
        matches.routes(simulate, &online);
    }
    pub fn update_context(&mut self, id: u64, value: &Value, simulate: bool) {
        if value.is_null() {
            self.matches.clear(id);
            self.refresh(simulate);
            return;
        }
        let Some((context, name)) = Context::parse(value) else {
            return;
        };
        let Some(client) = self.clients.get(&id) else {
            return;
        };
        let account = client.account;
        if context.expires <= Instant::now() || !self.claim(id, account, &name) {
            self.matches.clear(id);
            self.refresh(simulate);
            return;
        }
        if self
            .matches
            .contexts
            .get(&id)
            .is_none_or(|old| old.world != context.world || old.name != context.name)
        {
            self.matches.clear(id)
        }
        self.matches.contexts.insert(id, context);
        self.matches.dirty = true;
        self.refresh(simulate);
    }
    pub fn displace(&mut self, account: u64) {
        self.auth.accounts.remove(&account);
        self.auth.displaced.insert(account);
        for (&connection, client) in &mut self.clients {
            if client.account == account {
                client.silent = Instant::now();
                client.alert("Name claimed by a game account. Sign in with a new name.");
                client.send(json!({"type":"authError","code":"invalid"}));
                client.close(1008);
                self.matches.clear(connection);
            }
        }
    }
    pub fn claim(&mut self, id: u64, account: u64, name: &str) -> bool {
        if let Some(owner) = self.auth.owner(name)
            && owner != account
        {
            if self.auth.accounts[&owner].game {
                if let Some(client) = self.clients.get_mut(&id)
                    && client.refused != name
                {
                    client.refused = name.to_owned();
                    client.alert(&format!(
                        "Game name {name} is taken by another account. Sign in as {name}."
                    ));
                }
                return false;
            }
            self.displace(owner);
        }
        let Some(registered) = self.auth.accounts.get_mut(&account) else {
            return false;
        };
        registered.game = true;
        let renamed = normalize_name(&registered.name) != normalize_name(name);
        if renamed {
            registered.name = name.to_owned();
        }
        for (&connection, client) in &mut self.clients {
            if client.account != account {
                continue;
            }
            client.game = true;
            if !renamed {
                continue;
            }
            client.name = name.to_owned();
            client.alert(&format!("Game name registered: {name}"));
            self.matches.clear(connection);
        }
        true
    }
}
