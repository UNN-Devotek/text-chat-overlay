use super::*;

pub(super) fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The other player of a whisper. Every whisper names this player as sender or target,
/// so an own name that is neither is wrong. Without an own name the whisper counts as received.
fn peer<'a>(own: Option<&str>, sender: &'a str, target: Option<&'a str>) -> &'a str {
    match (own, target) {
        (Some(own), Some(target)) if same_name(own, sender) && !target.trim().is_empty() => target,
        _ => sender,
    }
}

impl Chat {
    pub(super) fn is_own(&self, sender: &str) -> bool {
        self.name
            .as_deref()
            .is_some_and(|own| same_name(own, sender))
    }
    pub(super) fn peer(&self, sender: &str, target: Option<&str>) -> String {
        peer(self.name.as_deref(), sender, target).to_owned()
    }
    /// The relay does not tell players their own name. Corrects the whispers that arrived before it
    /// was known and returns true if one changed.
    pub(super) fn learn_name(&mut self, name: &str, effects: &mut Vec<Effect>) -> bool {
        if self.is_own(name) {
            return false;
        }
        self.name = Some(name.to_owned());
        let mut changed = false;
        for entry in &mut self.rows {
            let row = &mut entry.row;
            let Some(old) = &row.peer else { continue };
            let new = peer(Some(name), &row.sender, entry.target.as_deref());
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
            let live = self.rows.iter().rev().filter(|e| !e.row.playback);
            let latest = live.map(|e| &e.row).find_map(|row| row.peer.clone());
            self.set_peer(latest, effects);
        }
        changed
    }
}
