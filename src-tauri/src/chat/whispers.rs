use super::*;

pub(super) fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

pub(super) enum Evidence {
    /// The game, or the echo of an own whisper.
    Certain,
    /// The echo of a public message. Another player can send the same text.
    Likely,
}

/// The relay does not tell players their own name, and it can differ from the name in the game.
#[derive(Default)]
pub(super) struct OwnNames {
    certain: Vec<String>,
    likely: Option<String>,
}

impl OwnNames {
    pub fn contain(&self, name: &str) -> bool {
        let names = if self.certain.is_empty() {
            self.likely.as_slice()
        } else {
            &self.certain
        };
        names.iter().any(|own| same_name(own, name))
    }
    /// Without an own name the whisper counts as received.
    fn peer<'a>(&self, sender: &'a str, target: Option<&'a str>) -> &'a str {
        target
            .filter(|target| self.contain(sender) && !target.trim().is_empty())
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
    pub(super) fn learn_name(
        &mut self,
        name: &str,
        evidence: Evidence,
        effects: &mut Vec<Effect>,
    ) -> bool {
        let names = &mut self.own_names;
        match evidence {
            Evidence::Certain if names.certain.iter().any(|own| same_name(own, name)) => {
                return false;
            }
            Evidence::Certain => names.certain.push(name.to_owned()),
            Evidence::Likely => names.likely = Some(name.to_owned()),
        }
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
