mod export;
mod held;
pub mod mode;
mod paths;
mod sender;

use std::{path::PathBuf, time::Duration};

use crate::{
    ids::{Channel, Id, Now, PlayerId},
    ipc::types::{self, BridgeStatus},
    relay::wire::{ClientFrame, PlayerListSchedule, World},
};
pub use export::{Export, parse};
use held::File;
pub use paths::{Fallback, discover, read};
use sender::Sender;

/// What the bridge mod tells, with held values where it is silent. Names are other players only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// Counts the worlds of one file.
    pub world_number: u64,
    pub world: Option<World>,
    pub wanted: bool,
    pub own_name: String,
    /// Tells which account of the token file the name belongs to.
    pub own_id: Option<PlayerId>,
    /// Includes the party and the nearby players.
    pub server: Vec<String>,
    pub party: Vec<String>,
    pub nearby: Vec<String>,
}

impl Snapshot {
    /// The players that a message on a game channel is for. `None` if it reaches nobody.
    fn players(&self, channel: Channel) -> Option<Vec<String>> {
        match channel {
            Channel::Local if !self.nearby.is_empty() => Some(self.nearby.clone()),
            // The relay ignores a party without the sender.
            Channel::Party if !self.party.is_empty() => {
                let own_name = std::iter::once(&self.own_name);
                Some(self.party.iter().chain(own_name).cloned().collect())
            }
            // The relay knows the players of the server.
            Channel::Server if self.world.is_some() || !self.server.is_empty() => Some(vec![]),
            _ => None,
        }
    }
}

pub enum Event {
    Start,
    AccountChanged,
    /// The computer slept, which the clock of the held values may leave out.
    Resumed,
    Stop,
    Tick,
    Discovered(Id, Vec<PathBuf>),
    /// One result per path, in the same order.
    Read(Id, Vec<Option<Export>>),
    Connected {
        socket: Id,
        random: u32,
    },
    Schedule(PlayerListSchedule),
    Disconnected(Id),
}

pub enum Effect {
    Discover(Id),
    Read(Id, Vec<PathBuf>),
    /// The game showed the name of this account.
    Named {
        id: PlayerId,
        name: String,
    },
    Send(Id, ClientFrame),
}

#[derive(Default)]
pub struct Bridge {
    running: bool,
    generation: Id,
    busy: bool,
    next: Duration,
    /// The game folder can become known, or change, while no file counts.
    discover: Duration,
    /// The first one that counts supplies the data.
    files: Vec<(PathBuf, File)>,
    sender: Sender,
}

impl Bridge {
    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        let time = now.mono;
        let mut effects = vec![];
        match event {
            Event::Start => self.running = true,
            Event::Stop => {
                self.running = false;
                self.files.clear();
                self.restart(time);
            }
            Event::AccountChanged | Event::Resumed => {
                for (_, file) in &mut self.files {
                    *file = File::default();
                }
                self.sender = Sender::default();
                self.restart(time);
            }
            Event::Discovered(id, paths) if self.busy && id == self.generation => {
                self.busy = false;
                self.keep_known(paths);
                self.discover = time + Duration::from_secs(10);
                self.next = match self.files.is_empty() {
                    true => self.discover,
                    false => time,
                };
            }
            Event::Read(id, exports) if self.busy && id == self.generation => {
                self.busy = false;
                self.next = time + Duration::from_secs(1);
                self.accept(now, exports, &mut effects);
            }
            Event::Connected { socket, random } => self.sender.connect(socket, random),
            Event::Schedule(schedule) => self.sender.schedule(schedule),
            Event::Disconnected(id) if self.sender.socket == Some(id) => {
                self.sender = Sender::default()
            }
            _ => {}
        }
        let snapshot = self.snapshot(now);
        self.sender.send(time, snapshot.as_ref(), &mut effects);
        if self.running && !self.busy && time >= self.next {
            self.busy = true;
            self.generation.0 += 1;
            let search = snapshot.is_none() && time >= self.discover;
            effects.push(match search || self.files.is_empty() {
                true => Effect::Discover(self.generation),
                false => Effect::Read(
                    self.generation,
                    self.files.iter().map(|(path, _)| path.clone()).collect(),
                ),
            });
        }
        effects
    }

    /// Ignores a search or read that is still under way.
    fn restart(&mut self, now: Duration) {
        self.busy = false;
        self.next = now;
        self.discover = now;
    }

    fn keep_known(&mut self, paths: Vec<PathBuf>) {
        let mut known = std::mem::take(&mut self.files);
        self.files = paths
            .into_iter()
            .map(
                |path| match known.iter().position(|(old, _)| *old == path) {
                    Some(index) => known.swap_remove(index),
                    None => (path, File::default()),
                },
            )
            .collect();
    }

    fn accept(&mut self, now: Now, exports: Vec<Option<Export>>, effects: &mut Vec<Effect>) {
        let mut is_news = false;
        for ((_, file), export) in self.files.iter_mut().zip(exports) {
            is_news |= export.is_some_and(|export| file.accept(export, now.mono));
        }
        if is_news
            && let Some(snapshot) = self.snapshot(now)
            && let Some(id) = snapshot.own_id
        {
            effects.push(Effect::Named {
                id,
                name: snapshot.own_name,
            });
        }
    }

    pub fn snapshot(&self, now: Now) -> Option<Snapshot> {
        self.files
            .iter()
            .find_map(|(_, file)| file.snapshot(now.mono))
    }

    /// Ends long before the held values, which also cover a long loading screen.
    pub fn is_in_world(&self, now: Now) -> bool {
        self.files
            .iter()
            .any(|(_, file)| file.is_in_world(now.mono))
    }

    /// A read every second also covers the end of held values and the player list timer.
    pub fn deadline(&self) -> Option<Duration> {
        (self.running && !self.busy).then_some(self.next)
    }

    pub fn players(&self, now: Now, channel: Channel) -> Option<Vec<String>> {
        self.snapshot(now)?.players(channel)
    }

    pub fn projection(&self, now: Now) -> types::Bridge {
        let Some(snapshot) = self.snapshot(now) else {
            let has_counted = self.files.iter().any(|(_, file)| file.has_counted());
            return types::Bridge {
                status: match has_counted {
                    true => BridgeStatus::Expired,
                    false => BridgeStatus::Waiting,
                },
                names: vec![],
                count: 0,
                sendable: vec![],
            };
        };
        let sendable = [Channel::Local, Channel::Party, Channel::Server]
            .into_iter()
            .filter(|channel| self.sender.socket.is_some() && snapshot.players(*channel).is_some())
            .collect();
        let names: Vec<_> = std::iter::once(snapshot.own_name)
            .chain(snapshot.server)
            .collect();
        types::Bridge {
            status: BridgeStatus::Live,
            count: names.len() as u32,
            names,
            sendable,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/bridge/tests.rs"]
mod tests;
