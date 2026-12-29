use super::*;

pub(super) fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Whether the whispers of this name can open.
pub(super) fn is_peer(name: &str) -> bool {
    !name.trim().is_empty() && !name.contains(char::is_control)
}

/// The relay does not tell players their own name, and it can differ from the name in the game.
#[derive(Default)]
pub(super) struct OwnNames {
    known: Vec<String>,
    /// The name that an echo proved. The bridge can report the name of another account.
    on_relay: Option<String>,
    candidate: Option<String>,
}

impl OwnNames {
    pub fn contain(&self, name: &str) -> bool {
        self.known.iter().any(|own| same_name(own, name))
    }
    /// The relay misses names that end in a hyphen and marks no mentions in playback.
    pub fn mentioned_in(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        self.known.iter().any(|own| {
            let mention = format!("@{}", own.trim().to_lowercase());
            text.match_indices(&mention).any(|(start, _)| {
                let rest = text[start + mention.len()..].trim_start_matches('.');
                !text[..start].ends_with(char::is_alphanumeric)
                    && !rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '-'))
            })
        })
    }
    /// Another player can send the same public text, so one echo does not prove the name.
    pub fn is_repeated(&mut self, sender: &str) -> bool {
        self.candidate
            .replace(sender.to_owned())
            .is_some_and(|last| same_name(&last, sender))
    }
    /// Between two own names only the name on the relay tells the direction.
    pub fn sent(&self, sender: &str, target: Option<&str>) -> bool {
        self.contain(sender)
            && (self.is_on_relay(sender)
                || target.map_or(self.on_relay.is_none(), |target| {
                    same_name(sender, target) || !self.contain(target)
                }))
    }
    /// For a row without a target. The peer can send the same text at the same time.
    pub fn may_have_written_to(&self, peer: &str, sender: &str) -> bool {
        self.sent(sender, None) || self.on_relay.is_none() && !same_name(peer, sender)
    }
    fn is_on_relay(&self, name: &str) -> bool {
        self.on_relay
            .as_deref()
            .is_some_and(|own| same_name(own, name))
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
    pub(super) fn learn_name(
        &mut self,
        name: &str,
        is_echo: bool,
        effects: &mut Vec<Effect>,
    ) -> bool {
        let is_known = self.is_own(name);
        if is_known && (!is_echo || self.own_names.is_on_relay(name)) {
            return false;
        }
        if !is_known {
            self.own_names.known.push(name.to_owned());
        }
        if is_echo {
            self.own_names.on_relay = Some(name.to_owned());
        }
        let count = self.rows.len();
        let own_names = &self.own_names;
        self.rows.retain(|Entry { row, target, .. }| {
            row.channel != Channel::Dm || target.is_some() || !own_names.sent(&row.sender, None)
        });
        let mut changed = self.rows.len() != count;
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
