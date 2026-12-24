use std::time::Duration;

/// Live evidence of the bridge mod. Names are other players only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub world: String,
    /// The same for every player on the server.
    pub world_id: Option<u64>,
    pub wanted: bool,
    pub own_name: String,
    /// Tells which account of the token file the name belongs to.
    pub own_id: Option<PlayerId>,
    /// Includes the party and the nearby players.
    pub server: Vec<String>,
    pub party: Option<Vec<String>>,
    pub nearby: Option<Vec<String>>,
    /// Monotonic time of the oldest list.
    pub observed_at: Duration,
}

impl Snapshot {
    fn players(&self, channel: Channel) -> Option<Vec<String>> {
        let others = |names: &Option<Vec<String>>| names.clone().filter(|names| !names.is_empty());
        match channel {
            Channel::Local => others(&self.nearby),
            // The relay ignores a party without the sender.
            Channel::Party => others(&self.party).map(|mut names| {
                names.push(self.own_name.clone());
                names
            }),
            // The relay knows the players of the server.
            Channel::Server => (self.world_id.is_some() || !self.server.is_empty()).then(Vec::new),
            _ => None,
        }
    }
}

mod cursor;
mod export;
pub mod install;
mod paths;
mod sender;
use crate::{
    ids::{Channel, Id, Now, PlayerId},
    ipc::types::{self, BridgeStatus},
    relay::wire::{ClientFrame, PlayerListSchedule},
};
use cursor::{Cursor, Live};
pub use export::{Export, Provider, parse};
pub use paths::{Candidate, Fallback, discover, read};
use sender::Sender;

pub struct Reading {
    pub started: Duration,
    pub export: Option<Export>,
}

pub enum Event {
    Start,
    AccountChanged,
    Stop,
    Tick,
    Discovered(Id, Vec<Candidate>),
    Read(Id, Vec<Reading>),
    Connected { socket: Id, random: u32 },
    Schedule(PlayerListSchedule),
    Disconnected(Id),
}

pub enum Effect {
    Discover(Id),
    Read(Id, Vec<Candidate>),
    Updated { snapshot: Snapshot, age_ms: u64 },
    Cleared,
    Send(Id, ClientFrame),
}

#[derive(Default)]
pub struct Bridge {
    running: bool,
    generation: Id,
    busy: bool,
    next: Duration,
    /// The game folder can become known, or change, while no mod answers.
    discover: Duration,
    paths: Vec<Candidate>,
    cursors: Vec<Cursor>,
    selected: Option<(usize, Live)>,
    conflict: bool,
    /// The mod wrote since the game started. A file of an earlier game never changes.
    answered: bool,
    sender: Sender,
}

impl Bridge {
    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        let now = now.mono;
        let mut effects = vec![];
        self.expire(now, &mut effects);
        match event {
            Event::Start => self.running = true,
            Event::Stop | Event::AccountChanged => {
                let switching = matches!(event, Event::AccountChanged);
                self.running &= switching;
                self.busy = false;
                self.next = now;
                self.discover = now;
                if !switching {
                    self.paths.clear()
                } else {
                    self.sender = Sender::default()
                }
                self.cursors = (0..self.paths.len()).map(|_| Cursor::default()).collect();
                self.clear(&mut effects);
                self.conflict = false;
                self.answered = false;
            }
            Event::Discovered(id, mut paths) if self.busy && id == self.generation => {
                self.busy = false;
                paths.truncate(64);
                let mut known: Vec<_> = self.paths.iter().zip(self.cursors.drain(..)).collect();
                self.cursors = paths
                    .iter()
                    .map(|new| {
                        let index = known.iter().position(|(old, _)| old.path == new.path);
                        index.map_or_else(Cursor::default, |index| known.swap_remove(index).1)
                    })
                    .collect();
                self.paths = paths;
                self.discover = now + Duration::from_secs(10);
                self.next = if self.paths.is_empty() {
                    self.discover
                } else {
                    now
                };
            }
            Event::Read(id, readings)
                if self.busy && id == self.generation && !self.paths.is_empty() =>
            {
                self.busy = false;
                self.next = now + Duration::from_secs(1);
                for (cursor, reading) in self.cursors.iter_mut().zip(readings) {
                    if let Some(doc) = reading.export
                        && reading.started <= now
                    {
                        self.answered |= cursor.accept(doc, reading.started, now)
                    }
                }
                self.select(now, &mut effects);
            }
            Event::Connected { socket, random } => self.sender.connect(socket, random),
            Event::Schedule(schedule) => self.sender.schedule(schedule),
            Event::Disconnected(id) if self.sender.socket == Some(id) => {
                self.sender = Sender::default()
            }
            _ => {}
        }
        self.sender
            .send(now, self.selected.as_ref().map(|(_, s)| s), &mut effects);
        if self.running && !self.busy && now >= self.next {
            self.busy = true;
            self.generation.0 += 1;
            let unanswered = self.selected.is_none() && now >= self.discover;
            effects.push(if self.paths.is_empty() || unanswered {
                Effect::Discover(self.generation)
            } else {
                Effect::Read(self.generation, self.paths.clone())
            });
        }
        effects
    }

    fn expire(&mut self, now: Duration, effects: &mut Vec<Effect>) {
        if self.selected.as_ref().is_some_and(|(_, s)| now >= s.until) {
            self.clear(effects);
        }
    }

    fn clear(&mut self, effects: &mut Vec<Effect>) {
        if self.selected.take().is_some() {
            effects.push(Effect::Cleared);
        }
    }

    fn select(&mut self, now: Duration, effects: &mut Vec<Effect>) {
        let mut live = self
            .cursors
            .iter()
            .enumerate()
            .filter_map(|(i, c)| Some((i, c.current(now)?)));
        let first = live.next();
        self.conflict = live.next().is_some();
        let Some((index, s)) = first.filter(|_| !self.conflict) else {
            self.clear(effects);
            return;
        };
        if let Some((path, old)) = &self.selected
            && *path == index
            && old.session == s.session
            && old.sequence == s.sequence
        {
            self.selected = Some((index, s.clone()));
            return;
        }
        effects.push(Effect::Updated {
            snapshot: s.snapshot.clone(),
            age_ms: s.age(now),
        });
        self.selected = Some((index, s.clone()));
    }

    pub fn deadline(&self) -> Option<Duration> {
        let live = self.selected.as_ref().map(|(_, s)| s);
        [
            self.sender.deadline(live),
            live.map(|s| s.until),
            (self.running && !self.busy).then_some(self.next),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// The players that a message on a game channel is for. `None` if it reaches nobody.
    pub fn players(&self, now: Now, channel: Channel) -> Option<Vec<String>> {
        let (_, live) = self.selected.as_ref().filter(|(_, s)| now.mono < s.until)?;
        live.snapshot.players(channel)
    }

    pub fn projection(&self, now: Now) -> types::Bridge {
        let mut view = types::Bridge {
            status: if self.conflict {
                BridgeStatus::Conflicting
            } else if self.answered {
                BridgeStatus::Expired
            } else {
                BridgeStatus::Waiting
            },
            names: vec![],
            count: 0,
            sendable: vec![],
        };
        if let Some((_, live)) = &self.selected
            && now.mono < live.until
        {
            view.status = BridgeStatus::Live;
            view.names = std::iter::once(&live.snapshot.own_name)
                .chain(&live.snapshot.server)
                .take(24)
                .map(|s| s.trim().to_owned())
                .collect();
            view.count = view.names.len() as u32;
            if self.sender.socket.is_some() {
                view.sendable = [Channel::Local, Channel::Party, Channel::Server]
                    .into_iter()
                    .filter(|channel| live.snapshot.players(*channel).is_some())
                    .collect();
            }
        }
        view
    }
}

#[cfg(test)]
#[path = "../../tests/bridge/tests.rs"]
mod tests;
