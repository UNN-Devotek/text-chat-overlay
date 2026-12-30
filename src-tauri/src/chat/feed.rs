use super::*;
use Channel::{Alert, Dm, Server};

const MAX_ROWS: usize = 2000;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const CUE_PAUSE: Duration = Duration::from_secs(3);

pub(super) fn keyword(words: &[String], text: &str) -> bool {
    if words.is_empty() {
        return false;
    }
    let text = text.to_lowercase();
    text.char_indices().any(|(i, _)| {
        (i == 0 || !text.as_bytes()[i - 1].is_ascii_alphanumeric())
            && words.iter().any(|word| text[i..].starts_with(word))
    })
}

/// The page shows and ignores names without directional controls.
pub(super) fn ignores(layout: &Layout, sender: &str) -> bool {
    let names = &layout.ignored_senders;
    !names.is_empty() && names.contains(format::display_text(sender.into()).trim())
}

impl Entry {
    fn projected(&self) -> Row {
        let mut row = self.row.clone();
        row.sender = format::display_text(row.sender);
        row
    }
}

impl Chat {
    pub(super) fn ignored(&self, row: &Row) -> bool {
        row.channel != Alert && ignores(&self.layout, &row.sender)
    }
    pub fn rows(&self) -> Vec<Row> {
        self.rows
            .iter()
            .filter(|e| !self.ignored(&e.row))
            .map(Entry::projected)
            .collect()
    }
    fn retained(&self, key: Id) -> Option<&Row> {
        let index = self.rows.binary_search_by_key(&key, |e| e.row.key).ok()?;
        let row = &self.rows[index].row;
        (!self.ignored(row)).then_some(row)
    }
    pub fn link(&self, key: Id, span: u32) -> Option<&str> {
        let row = self.retained(key)?;
        let ChatSpan::Link { url, .. } = row.spans.get(span as usize)? else {
            return None;
        };
        format::web_url(url)?;
        Some(url)
    }
    pub(super) fn covers(&self, channel: Channel, peer: Option<&String>) -> bool {
        match &self.view {
            View::Combined => channel != Dm,
            View::Channel { id } => channel == Alert || *id == channel,
            View::Whisper { peer: shown } => peer == Some(shown),
            View::Inbox => channel == Dm,
        }
    }
    pub(super) fn purge_server(&mut self, effects: &mut Vec<Effect>) {
        let remove: Vec<_> = self
            .rows
            .iter()
            .filter(|e| e.row.channel == Server && !self.ignored(&e.row))
            .map(|e| e.row.key)
            .collect();
        self.rows.retain(|e| e.row.channel != Server);
        if !remove.is_empty() {
            effects.push(update(UpdateBody::Feed {
                remove,
                append: vec![],
            }));
        }
    }
    pub(super) fn receive(
        &mut self,
        time: Duration,
        batch: Vec<IncomingMessage>,
        playback: bool,
        effects: &mut Vec<Effect>,
    ) {
        let prior = self.sequence;
        let mut remove = Vec::new();
        let mut stored: usize = self.rows.iter().map(|e| e.raw.len()).sum();
        let mut corrected = false;
        for msg in batch {
            if playback
                && self.rows.iter().any(|e| {
                    e.row.timestamp.0 == msg.timestamp
                        && e.row.channel == msg.channel
                        && e.row.sender == msg.sender
                        && e.raw == msg.message
                })
            {
                continue;
            }
            let spans = format::spans(&msg.message);
            let text = format::plain(&spans);
            let mut target = msg.whisper_target;
            if msg.channel == Dm && target.is_none() {
                target = self.sent_to(&text).filter(|peer| {
                    !playback && self.own_names.may_have_written_to(peer, &msg.sender)
                });
                if target.is_none() && self.own_names.sent(&msg.sender, None) {
                    continue;
                }
            }
            self.sequence += 1;
            let echo = !playback && self.is_echo(msg.channel, &text, target.as_deref());
            if echo && (msg.channel == Dm || self.own_names.is_repeated(&msg.sender)) {
                corrected |= self.learn_name(&msg.sender, true, effects);
            }
            let peer = (msg.channel == Dm).then(|| self.peer(&msg.sender, target.as_deref()));
            let tag = format::tag(msg.tag);
            let mention =
                msg.has_mention || !self.is_own(&msg.sender) && self.own_names.mentioned_in(&text);
            let row = Row {
                key: Id(self.sequence),
                timestamp: Millis(msg.timestamp),
                channel: msg.channel,
                sender: msg.sender,
                tag_color: tag
                    .as_ref()
                    .and_then(|_| format::color(msg.tag_color.as_deref())),
                tag,
                color: format::color(msg.color.as_deref()),
                msg_color: format::color(msg.msg_color.as_deref()),
                peer,
                spans,
                mention,
                keyword: keyword(&self.keywords, &text),
                playback,
            };
            let mut entry = Entry {
                row,
                raw: msg.message,
                target,
                dot: false,
                unread: false,
                mention: false,
                jumpable: false,
            };
            if !self.ignored(&entry.row) {
                self.reveal(msg.channel);
            }
            if !playback {
                let own = echo
                    || self
                        .own_names
                        .sent(&entry.row.sender, entry.target.as_deref());
                self.attention(time, own, &mut entry, effects);
            }
            stored += entry.raw.len();
            self.rows.push_back(entry);
            while (self.rows.len() > MAX_ROWS || stored > MAX_BYTES)
                && let Some(old) = self.rows.pop_front()
            {
                stored -= old.raw.len();
                if old.row.key.0 <= prior && !self.ignored(&old.row) {
                    remove.push(old.row.key);
                }
            }
        }
        let mut append: Vec<_> = self
            .rows
            .iter()
            .rev()
            .take_while(|e| e.row.key.0 > prior)
            .filter(|e| !self.ignored(&e.row))
            .map(Entry::projected)
            .collect();
        append.reverse();
        if corrected {
            effects.insert(0, Effect::Snapshot);
        } else if !remove.is_empty() || !append.is_empty() {
            effects.insert(0, update(UpdateBody::Feed { remove, append }));
        }
    }
    fn attention(
        &mut self,
        time: Duration,
        own: bool,
        entry: &mut Entry,
        effects: &mut Vec<Effect>,
    ) {
        let row = &entry.row;
        if self.ignored(row) || !self.visible(row.channel) {
            return;
        }
        let covered = self.covers(row.channel, row.peer.as_ref());
        if covered {
            effects.push(action(UiAction::Activity));
        }
        if row.channel == Alert {
            return;
        }
        if let Some(peer) = &row.peer {
            if !whispers::is_peer(peer) {
                return;
            }
            self.set_peer(Some(peer.clone()), effects);
            entry.unread = peer == &row.sender
                && !matches!(&self.view,View::Whisper{peer:p} if p==peer)
                && !own;
            if entry.unread {
                self.play(Cue::Notification, row, time, effects);
            }
            return;
        }
        if own {
            return;
        }
        entry.dot = self.dots && !covered;
        if row.mention || row.keyword {
            entry.mention = !covered;
            if !covered {
                effects.push(action(UiAction::Activity));
            }
            effects.push(Effect::AutoAppear);
            self.play(Cue::Notification, row, time, effects);
        } else {
            self.play(Cue::Message, row, time, effects);
        }
    }

    /// A channel or conversation that is not on screen plays each cue once, until the player opens
    /// it. A notification interrupts the pause after the sound of a message, never the reverse.
    fn play(&mut self, cue: Cue, row: &Row, time: Duration, effects: &mut Vec<Effect>) {
        let is_on = match cue {
            Cue::Message => self.message_sound,
            Cue::Notification => self.notification_sound,
        };
        let is_paused = self.last_cue.is_some_and(|(last, at)| {
            time.saturating_sub(at) < CUE_PAUSE && (last == Cue::Notification || last == cue)
        });
        let source = (row.channel, row.peer.clone(), cue);
        if is_on && !is_paused && !self.cued.contains(&source) {
            if !self.covers(row.channel, row.peer.as_ref()) {
                self.cued.insert(source);
            }
            self.last_cue = Some((cue, time));
            effects.push(action(UiAction::Sound { cue }));
        }
    }
}
