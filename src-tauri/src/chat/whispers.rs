use super::*;

pub(super) fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The relay does not tell players their own name, and it can differ from the name in the game.
#[derive(Default)]
pub(super) struct OwnNames {
    known: Vec<String>,
    candidate: Option<String>,
}

impl OwnNames {
    pub fn contain(&self, name: &str) -> bool {
        self.known.iter().any(|own| same_name(own, name))
    }
    /// Another player can send the same public text, so one echo does not prove the name.
    pub fn is_repeated(&mut self, sender: &str) -> bool {
        self.candidate
            .replace(sender.to_owned())
            .is_some_and(|last| same_name(&last, sender))
    }
    /// One of two own names belongs to another account of the player, so a whisper between them
    /// counts as received.
    pub fn sent(&self, sender: &str, target: Option<&str>) -> bool {
        self.contain(sender)
            && target.is_none_or(|target| same_name(sender, target) || !self.contain(target))
    }
    fn peer<'a>(&self, sender: &'a str, target: Option<&'a str>) -> &'a str {
        target
            .filter(|target| self.sent(sender, Some(target)) && !target.trim().is_empty())
            .unwrap_or(sender)
    }
}

impl Chat {
    pub(super) fn is_own(&self, sender: &str) -> bool {
        self.own_names.contain(sender)
    }
    pub(super) fn peer(&self, sender: &str, target: Option<&str>) -> String {
        self.own_names.peer(sender, target).to_owned()
    }
    /// Corrects the whispers that arrived before the name was known. Returns true if one changed.
    pub(super) fn learn_name(&mut self, name: &str, effects: &mut Vec<Effect>) -> bool {
        if self.is_own(name) {
            return false;
        }
        self.own_names.known.push(name.to_owned());
        let mut changed = false;
        for entry in &mut self.rows {
            let row = &mut entry.row;
            let Some(old) = &row.peer else { continue };
            let new = self.own_names.peer(&row.sender, entry.target.as_deref());
            if old != new {
                row.peer = Some(new.to_owned());
                entry.unread = false;
                changed = true;
            }
        }
        if self
            .last_peer
            .as_deref()
            .is_some_and(|peer| self.is_own(peer))
        {
            let rows = self.rows.iter().rev().map(|entry| &entry.row);
            let latest = rows
                .filter(|row| !row.playback && !self.ignored(row))
                .find_map(|row| row.peer.clone());
            self.set_peer(latest, effects);
        }
        changed
    }
}
