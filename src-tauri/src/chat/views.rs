use super::{feed::ignores, *};
use Channel::{Alert, Clan, Dm, Event as Events, Global, Local, Party, Server, Trade};
const ORDER: [Channel; 7] = [Global, Server, Events, Trade, Local, Party, Clan];

impl Chat {
    pub fn tabs(&self) -> Vec<Channel> {
        let mut tabs = Vec::new();
        for &id in self.layout.order.iter().chain(&ORDER) {
            if self.visible(id) && !tabs.contains(&id) {
                tabs.push(id);
            }
        }
        tabs
    }
    pub(super) fn visible(&self, id: Channel) -> bool {
        id == Alert
            || (!self.layout.hidden.contains(&id)
                && (!id.needs_game_context() || self.is_present(id)))
    }
    fn is_present(&self, id: Channel) -> bool {
        let has_world = self.in_world || self.kept == Some(id);
        match id {
            Server => has_world,
            Local => has_world && self.revealed.contains(&id),
            _ => self.revealed.contains(&id),
        }
    }
    pub(super) fn present_game_channels(&self) -> Vec<Channel> {
        let mut channels = vec![Local, Party, Server];
        channels.retain(|&id| self.is_present(id));
        channels
    }
    pub(super) fn set_in_world(&mut self, in_world: bool) {
        if self.in_world == in_world {
            return;
        }
        self.in_world = in_world;
        self.kept = match self.view {
            View::Channel { id } if !in_world && self.drafts.contains_key(&self.view) => Some(id),
            _ => None,
        };
        if self.startup || !self.valid(&self.public) {
            self.public = self.initial();
        }
        if self.startup {
            self.view = self.public.clone();
        } else if !self.valid(&self.view) {
            self.away = Some(std::mem::replace(&mut self.view, self.public.clone()));
        } else if in_world
            && !self.drafts.contains_key(&self.view)
            && let Some(view) = self.away.take()
            && self.valid(&view)
        {
            self.public = view.clone();
            self.view = view;
        }
        self.mark_read();
    }
    pub(super) fn valid(&self, view: &View) -> bool {
        match view {
            View::Channel { id } => !matches!(id, Alert | Dm) && self.visible(*id),
            View::Whisper { peer } => whispers::is_peer(peer) && self.visible(Dm),
            View::Inbox => self.visible(Dm),
            View::Combined => true,
        }
    }
    fn channel_or_all(&self, id: Option<Channel>) -> View {
        id.filter(|&id| self.visible(id))
            .map_or(View::Combined, |id| View::Channel { id })
    }
    pub(super) fn go_global(&mut self) {
        self.select(self.channel_or_all(Some(Global)));
    }
    fn initial(&self) -> View {
        self.channel_or_all(self.layout.default_key)
    }
    pub(super) fn reveal(&mut self, id: Channel) {
        if !id.needs_game_context() {
            return;
        }
        let before = self.initial();
        self.revealed.insert(id);
        let moved = self.startup && self.initial() != before;
        let server_opened =
            id == Server && self.is_present(Server) && !std::mem::replace(&mut self.server, true);
        let reapply =
            server_opened && self.layout.default_key == Some(Server) && self.visible(Server);
        if moved || (reapply && !self.drafts.contains_key(&self.view)) {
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
        self.message_sound = notifications.message_sound != MessageSound::None;
        self.notification_sound = notifications.notification_sound != NotificationSound::None;
        self.keywords = keywords;
        if self.startup || !self.valid(&self.public) {
            self.public = self.initial();
        }
        if self.startup || !self.valid(&self.view) {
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
        self.away = None;
        if view != self.view {
            self.kept = None;
        }
        if matches!(view, View::Combined | View::Channel { .. }) {
            self.public = view.clone();
        }
        self.view = view;
        self.mark_read();
    }
    fn mark_read(&mut self) {
        for entry in &mut self.rows {
            let row = &entry.row;
            if self.view == (View::Channel { id: row.channel }) {
                entry.dot = false;
                entry.mention = false;
            }
            if self.view == View::Combined
                && row.channel != Dm
                && !self.layout.hidden.contains(&row.channel)
            {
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
        let mut views = vec![View::Combined];
        views.extend(self.tabs().into_iter().map(|id| View::Channel { id }));
        if self.visible(Dm) {
            views.push(View::Inbox);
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
        let busiest = self.tabs().into_iter().rev().max_by_key(count)?;
        let mut unseen = self.rows.iter().filter(|e| e.mention);
        let oldest = unseen.find(|e| e.row.channel == busiest)?;
        Some(oldest.row.key)
    }
}
