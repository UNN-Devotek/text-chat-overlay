use super::{Snapshot, World, export::Export};
use crate::ids::PlayerId;
use std::{collections::BTreeSet, time::Duration};

/// Covers a HUD reload of two minutes, the first write of the new HUD and a slow computer.
const HOLD: Duration = Duration::from_secs(300);
/// Three write intervals. The mod writes nothing in the main menu.
const LEFT: Duration = Duration::from_secs(30);
/// A new HUD can show empty lists before the game fills them.
const SETTLE: Duration = Duration::from_secs(15);

#[derive(Default)]
pub(super) struct File {
    time: Option<f64>,
    held: Option<Held>,
}

impl File {
    /// Whether the document counts. The first one can be the leftover of an earlier game.
    pub fn accept(&mut self, doc: Export, now: Duration) -> bool {
        let earlier = self.time.replace(doc.time);
        let counts = earlier.is_some_and(|time| time != doc.time);
        if counts {
            self.held.get_or_insert_default().update(doc, now);
        }
        counts
    }

    pub fn has_counted(&self) -> bool {
        self.held.is_some()
    }

    pub fn snapshot(&self, now: Duration) -> Option<Snapshot> {
        self.held.as_ref()?.snapshot(now)
    }

    pub fn is_in_world(&self, now: Duration) -> bool {
        self.held.as_ref().is_some_and(|held| {
            now < held.updated + LEFT
                && (held.world_at(now).is_some() || !held.server.at(now).is_empty())
        })
    }
}

#[derive(Default)]
struct Held {
    updated: Duration,
    own_name: String,
    own_id: Option<PlayerId>,
    wanted: bool,
    world_number: u64,
    /// With the time when it ends.
    world: Option<(World, Duration)>,
    /// The last names of `server`, also after an empty list.
    known: BTreeSet<String>,
    server: List,
    party: List,
    nearby: List,
}

impl Held {
    fn update(&mut self, doc: Export, now: Duration) {
        if self.is_another_world(&doc) {
            self.world_number += 1;
            self.world = None;
            self.known.clear();
            self.server = List::default();
            self.nearby = List::default();
        }
        if let Some(names) = doc.server.as_ref().filter(|names| !names.is_empty()) {
            self.known = lowercase(names);
        }
        // After a pause the lists can come from a new HUD.
        let paused = now.saturating_sub(self.updated) >= SETTLE;
        for (list, names) in [
            (&mut self.server, doc.server),
            (&mut self.party, doc.party),
            // The player moves, so an unknown list does not stand for the earlier place.
            (&mut self.nearby, doc.nearby.or_else(|| Some(vec![]))),
        ] {
            if paused {
                list.empty_since = None;
            }
            list.update(names, now);
        }
        if let Some(mut world) = doc.world {
            world.details = world.details.or_else(|| self.world_at(now)?.details);
            self.world = Some((world, now + HOLD));
        }
        self.updated = now;
        self.own_name = doc.own_name;
        self.own_id = doc.own_id;
        self.wanted = doc.wanted;
    }

    fn is_another_world(&self, doc: &Export) -> bool {
        if let (Some((known, _)), Some(world)) = (self.world, doc.world) {
            return known.id != world.id;
        }
        // The party stays together, so its names do not tell worlds apart.
        let party = lowercase(self.party.names.iter().chain(doc.party.iter().flatten()));
        let known = &self.known - &party;
        let shown = &lowercase(doc.server.iter().flatten()) - &party;
        !known.is_empty() && !shown.is_empty() && known.is_disjoint(&shown)
    }

    fn world_at(&self, now: Duration) -> Option<World> {
        self.world
            .filter(|(_, end)| now < *end)
            .map(|(world, _)| world)
    }

    fn snapshot(&self, now: Duration) -> Option<Snapshot> {
        if now >= self.updated + HOLD {
            return None;
        }
        let party = self.party.at(now).to_vec();
        let nearby = self.nearby.at(now).to_vec();
        let mut server = self.server.at(now).to_vec();
        let mut seen = lowercase(&server);
        // The map of the game leaves out the members of the player's team.
        for name in party.iter().chain(&nearby) {
            if seen.insert(name.to_lowercase()) {
                server.push(name.clone());
            }
        }
        Some(Snapshot {
            world_number: self.world_number,
            world: self.world_at(now),
            wanted: self.wanted,
            own_name: self.own_name.clone(),
            own_id: self.own_id,
            server,
            party,
            nearby,
        })
    }
}

#[derive(Default)]
struct List {
    names: Vec<String>,
    end: Duration,
    empty_since: Option<Duration>,
}

impl List {
    fn at(&self, now: Duration) -> &[String] {
        if now < self.end { &self.names } else { &[] }
    }

    fn update(&mut self, names: Option<Vec<String>>, now: Duration) {
        let Some(names) = names else {
            self.empty_since = None;
            return;
        };
        if names.is_empty() {
            let since = *self.empty_since.get_or_insert(now);
            if now.saturating_sub(since) < SETTLE {
                return;
            }
        }
        *self = Self {
            names,
            end: now + HOLD,
            empty_since: None,
        };
    }
}

fn lowercase<'a>(names: impl IntoIterator<Item = &'a String>) -> BTreeSet<String> {
    names.into_iter().map(|name| name.to_lowercase()).collect()
}
