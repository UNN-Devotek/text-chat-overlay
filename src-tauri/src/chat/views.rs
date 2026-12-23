use super::{feed::ignores, *};
use Channel::{Alert, Clan, Dm, Event as Events, Global, Local, Party, Server, Trade};
const GAME: [Channel; 6] = [Global, Trade, Events, Local, Party, Server];

impl Chat {
    pub fn tabs(&self) -> Vec<Channel> {
        let mut tabs = Vec::new();
        for &id in self
            .layout
            .orders
            .get(&Group::Game)
            .into_iter()
            .flatten()
            .chain(&GAME)
        {
            if GAME.contains(&id) && self.visible(id) && !tabs.contains(&id) {
                tabs.push(id);
            }
        }
        tabs
    }
    pub(super) fn visible(&self, id: Channel) -> bool {
        id == Alert
            || (!self.layout.hidden.contains(&id)
                && (!id.needs_game_context() || self.revealed.contains(&id)))
    }
    pub(super) fn valid(&self, view: &View) -> bool {
        match view {
            View::Channel { id } => !matches!(id, Alert | Dm) && self.visible(*id),
            View::Whisper { peer } => {
                !peer.trim().is_empty() && !peer.contains(char::is_control) && self.visible(Dm)
            }
            View::Inbox => self.visible(Dm),
            View::Combined => true,
        }
    }
    pub(super) fn fallback(&self) -> View {
        if self.visible(Global) {
            return View::Channel { id: Global };
        }
        self.tabs()
            .first()
            .map_or(View::Combined, |&id| View::Channel { id })
    }
    fn initial(&self) -> View {
        self.layout
            .default_key
            .filter(|&id| GAME.contains(&id) && self.visible(id))
            .map_or_else(|| self.fallback(), |id| View::Channel { id })
    }
    pub(super) fn reveal(&mut self, id: Channel) {
        if !id.needs_game_context() {
            return;
        }
        let before = self.initial();
        self.revealed.insert(id);
        let moved = self.startup && self.initial() != before;
        let server_opened = id == Server && !std::mem::replace(&mut self.server, true);
        let reapply =
            server_opened && self.layout.default_key == Some(Server) && self.visible(Server);
        if (moved || reapply) && !self.drafts.contains_key(&self.view) {
            self.public = self.initial();
            self.view = self.public.clone();
            self.mark_read();
        }
    }
    pub(super) fn settings(
        &mut self,
        layout: Layout,
        notifications: Notifications,
        dots: bool,
        effects: &mut Vec<Effect>,
    ) {
        let keywords: Vec<_> = notifications
            .notify_keywords
            .iter()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| s.chars().count() >= 2)
            .collect();
        let changed = keywords != self.keywords;
        if changed || layout.ignored_senders != self.layout.ignored_senders {
            effects.push(Effect::Snapshot);
        }
        if layout.ignored_senders != self.layout.ignored_senders {
            self.revealed.extend(
                self.rows
                    .iter()
                    .filter(|e| {
                        e.row.channel.needs_game_context() && !ignores(&layout, &e.row.sender)
                    })
                    .map(|e| e.row.channel),
            );
        }
        self.layout = layout;
        self.dots = dots;
        self.sound = notifications.notify_sound_enabled;
        self.keywords = keywords;
        if self.startup || !self.valid(&self.public) {
            self.public = self.initial();
        }
        let at_startup = self.startup && !self.drafts.contains_key(&self.view);
        if at_startup || !self.valid(&self.view) {
            self.view = self.public.clone();
        }
        if self
            .last_peer
            .as_ref()
            .is_some_and(|p| ignores(&self.layout, p))
        {
            self.set_peer(None, effects);
        }
        for entry in &mut self.rows {
            if changed {
                entry.row.keyword =
                    super::feed::keyword(&self.keywords, &format::plain(&entry.row.spans));
                entry.mention &= entry.row.keyword || entry.row.mention;
                entry.jumpable &= entry.row.keyword || entry.row.mention;
            }
            if self.layout.hidden.contains(&entry.row.channel)
                || ignores(&self.layout, &entry.row.sender)
            {
                entry.dot = false;
                entry.mention = false;
                entry.unread = false;
                entry.jumpable = false;
            }
            entry.dot &= dots;
        }
        self.mark_read();
    }
    pub(super) fn select(&mut self, view: View) {
        for entry in &mut self.rows {
            entry.jumpable = false;
        }
        self.activate(view);
    }
    fn activate(&mut self, view: View) {
        self.startup = false;
        if matches!(
            view,
            View::Combined
                | View::Channel {
                    id: Global | Trade | Events | Server | Party | Local
                }
        ) {
            self.public = view.clone();
        }
        self.view = view;
        self.mark_read();
    }
    fn mark_read(&mut self) {
        let combined = matches!(self.view, View::Combined | View::Channel { id: Global });
        for entry in &mut self.rows {
            let row = &entry.row;
            if self.view == (View::Channel { id: row.channel }) {
                entry.dot = false;
                entry.mention = false;
            }
            if combined && row.channel != Dm && !self.layout.hidden.contains(&row.channel) {
                entry.mention = false;
            }
            if let View::Whisper { peer } = &self.view
                && row.peer.as_ref() == Some(peer)
            {
                entry.unread = false;
            }
        }
    }
    pub(super) fn cycle(&mut self, backward: bool) {
        let mut views: Vec<_> = self
            .tabs()
            .into_iter()
            .map(|id| View::Channel { id })
            .collect();
        if self.visible(Clan) {
            views.push(View::Channel { id: Clan });
        }
        if self.visible(Dm) {
            views.push(View::Inbox);
        }
        if views.is_empty() {
            return;
        }
        if backward {
            views.reverse();
        }
        let index = views
            .iter()
            .position(|v| {
                v == &self.view || (*v == View::Inbox && matches!(self.view, View::Whisper { .. }))
            })
            .map_or(0, |i| (i + 1) % views.len());
        self.select(views[index].clone());
    }
    pub(super) fn navigate(&mut self, nav: Navigation, effects: &mut Vec<Effect>) {
        match nav {
            Navigation::Select { view } if self.valid(&view) => self.select(view),
            Navigation::Jump { key } => {
                if let Some(entry) = self
                    .rows
                    .iter()
                    .find(|e| e.row.key == key && (e.mention || e.jumpable))
                {
                    let id = entry.row.channel;
                    for e in &mut self.rows {
                        e.jumpable =
                            (e.mention || e.jumpable) && e.row.channel == id && e.row.key != key;
                    }
                    self.activate(View::Channel { id });
                    effects.push(action(UiAction::Center { key }));
                } else {
                    effects.push(Effect::InvalidNavigation);
                }
            }
            Navigation::Dismiss { key } => {
                if let Some(entry) = self.rows.iter_mut().find(|e| e.row.key == key) {
                    entry.mention = false;
                    entry.jumpable = false;
                }
            }
            Navigation::Ignore { ref sender } | Navigation::Unignore { ref sender }
                if !sender.trim().is_empty() =>
            {
                effects.push(Effect::Save(nav))
            }
            Navigation::Recent { .. } => effects.push(Effect::Save(nav)),
            _ => effects.push(Effect::InvalidNavigation),
        }
    }
    /// The next match of the jump in progress, else the oldest mention of the busiest channel.
    pub(super) fn jump(&self) -> Option<Id> {
        if let Some(entry) = self.rows.iter().find(|e| e.jumpable) {
            return Some(entry.row.key);
        }
        let mut counts = BTreeMap::new();
        for entry in self.rows.iter().filter(|e| e.mention) {
            *counts.entry(entry.row.channel).or_insert(0usize) += 1;
        }
        let count = |id: &Channel| counts.get(id).copied().unwrap_or_default();
        let tabs = self.tabs();
        let busiest = if count(&Clan) > tabs.iter().map(count).sum() {
            Clan
        } else {
            tabs.into_iter().rev().max_by_key(count)?
        };
        let mut unseen = self.rows.iter().filter(|e| e.mention);
        let oldest = unseen.find(|e| e.row.channel == busiest)?;
        Some(oldest.row.key)
    }
}
