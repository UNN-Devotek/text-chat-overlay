use crate::{
    auth::{norm, valid},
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
    channels: Option<Vec<u8>>,
}
impl Context {
    fn parse(v: &Value) -> Option<(Self, String)> {
        let s: Sample = serde_json::from_value(v.clone()).ok()?;
        if !valid(&s.name)
            || s.world.is_empty()
            || s.world.len() > 64
            || !s
                .world
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || !(0.0..=60000.0).contains(&s.age)
        {
            return None;
        }
        let lists = [s.nearby, s.party, Some(s.server)];
        if lists
            .iter()
            .flatten()
            .any(|list| list.len() > 24 || list.iter().any(|n| !valid(n)))
        {
            return None;
        }
        Some((
            Self {
                world: s.world,
                expires: Instant::now() + Duration::from_secs_f64((30.0 - s.age / 1000.0).max(0.0)),
                name: norm(&s.name),
                first: lists.each_ref().map(|list| list.as_ref()?.first().cloned()),
                lists: lists
                    .map(|list| list.map(|names| names.iter().map(|name| norm(name)).collect())),
                channels: None,
            },
            s.name.trim().to_owned(),
        ))
    }
    fn lists(&self, i: usize, name: &str) -> bool {
        self.lists[i].as_ref().is_some_and(|l| l.contains(name))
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
        self.edges.retain(|&(a, b, _), _| a != id && b != id);
        self.dirty = true;
    }
    pub fn reaches(&self, id: u64, ch: u8, other: u64) -> bool {
        self.reachable
            .get(&(id, ch))
            .is_some_and(|set| set.contains(&other))
    }
    fn update_edges(&mut self, now: Instant) {
        let mut edges = HashMap::new();
        for (&a, x) in &self.contexts {
            for (&b, y) in &self.contexts {
                if b <= a || x.name == y.name {
                    continue;
                }
                for i in 0..3 {
                    if x.lists[i].is_none() || y.lists[i].is_none() {
                        continue;
                    }
                    let key = (a, b, i);
                    if x.lists(i, &y.name) && y.lists(i, &x.name) {
                        edges.insert(key, None);
                    } else if i != 0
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
            .map(|x| x.expires)
            .chain(self.edges.values().flatten().copied())
            .min();
    }
    fn routes(&mut self, simulate: bool, online: &HashSet<String>) {
        self.reachable.clear();
        self.peers.clear();
        for (i, ch) in CHANNELS.into_iter().enumerate() {
            let mut direct: HashMap<u64, Vec<u64>> = HashMap::new();
            for &(a, b, k) in self.edges.keys() {
                if k == i {
                    direct.entry(a).or_default().push(b);
                    direct.entry(b).or_default().push(a);
                }
            }
            for (&id, x) in &self.contexts {
                let mut pending = direct.get(&id).cloned().unwrap_or_default();
                let mut seen = HashSet::new();
                while let Some(peer) = pending.pop() {
                    if peer != id
                        && seen.insert(peer)
                        && ch != 0
                        && let Some(next) = direct.get(&peer)
                    {
                        pending.extend(next)
                    }
                }
                if !seen.is_empty() {
                    self.reachable.insert((id, ch), seen);
                }
                if simulate
                    && let Some(name) = &x.first[i]
                    && !online.contains(&norm(name))
                {
                    self.peers.insert((id, ch), name.clone());
                }
            }
        }
    }
}
impl Hub {
    pub fn refresh(&mut self, simulate: bool) {
        let now = Instant::now();
        let m = &mut self.matches;
        if !m.dirty && m.next.is_none_or(|t| t > now) {
            return;
        }
        m.dirty = false;
        m.contexts.retain(|&id, x| {
            if x.expires > now {
                return true;
            }
            if (x.channels.as_ref().is_some_and(|v| !v.is_empty())
                || self
                    .clients
                    .get(&id)
                    .is_some_and(|client| client.pending_context.is_some()))
                && let Some(c) = self.clients.get_mut(&id)
            {
                c.context_state(&x.world, &[]);
            }
            false
        });
        m.update_edges(now);
        let online = self.clients.values().map(|c| norm(&c.name)).collect();
        m.routes(simulate, &online);
        for (&id, x) in &mut m.contexts {
            let channels: Vec<_> = CHANNELS
                .into_iter()
                .filter(|&ch| {
                    m.reachable.contains_key(&(id, ch)) || m.peers.contains_key(&(id, ch))
                })
                .collect();
            if x.channels.as_ref() != Some(&channels)
                && let Some(c) = self.clients.get_mut(&id)
            {
                c.context_state(&x.world, &channels);
                x.channels = Some(channels)
            }
        }
    }
    pub fn context(&mut self, id: u64, v: &Value, simulate: bool) {
        if v.is_null() {
            if let Some(client) = self.clients.get_mut(&id) {
                client.pending_context = None;
            }
            self.matches.clear(id);
            self.refresh(simulate);
            return;
        }
        let Some((mut x, name)) = Context::parse(v) else {
            return;
        };
        let Some(client) = self.clients.get(&id) else {
            return;
        };
        let account = client.account;
        if x.expires <= Instant::now() || !self.claim(id, account, &name) {
            self.matches.clear(id);
            if let Some(client) = self.clients.get_mut(&id) {
                client.context_state(&x.world, &[]);
            }
            self.refresh(simulate);
            return;
        }
        if let Some(old) = self.matches.contexts.get(&id)
            && old.world == x.world
            && old.name == x.name
        {
            x.channels = old.channels.clone()
        } else {
            self.matches.clear(id)
        }
        self.matches.contexts.insert(id, x);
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
                self.alert(id, "Game name is taken");
                return false;
            }
            self.displace(owner);
        }
        let Some(registered) = self.auth.accounts.get_mut(&account) else {
            return false;
        };
        registered.game = true;
        let renamed = norm(&registered.name) != norm(name);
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
            if connection != id
                && let Some(previous) = self.matches.contexts.get(&connection)
            {
                client.context_state(&previous.world, &[]);
            }
            self.matches.clear(connection);
        }
        true
    }
}
