mod feed;
mod routes;
mod send;
#[cfg(test)]
#[path = "../../tests/overlay/chat/tests.rs"]
mod tests;
mod views;
mod whispers;

use crate::{
    format,
    ids::{Channel, Id, Millis, Now},
    ipc::types::{
        Chat as Section, ChatSpan, Code, Cue, Draft, DraftEdit, Navigation, Route, Row,
        Section as Change, Submission, Submit, Target, UiAction, UpdateBody, View,
    },
    relay::wire::{IncomingMessage, OutgoingMessage},
    settings::model::{Layout, MessageSound, NotificationSound, Notifications},
};
pub use routes::page;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::Duration,
};
use whispers::OwnNames;

pub enum Event {
    Account {
        generation: Id,
        active: bool,
    },
    Settings {
        layout: Box<Layout>,
        notifications: Notifications,
        dots: bool,
    },
    Connected {
        account: Id,
        socket: Id,
        own_name: Option<String>,
        playback: Vec<IncomingMessage>,
    },
    Live {
        socket: Id,
        message: IncomingMessage,
    },
    Lost {
        socket: Id,
    },
    /// The computer slept. Send it before the connection ends.
    Resumed,
    Game(bool),
    Bridge {
        socket: Option<Id>,
        own_name: Option<String>,
        sendable: Vec<Channel>,
        in_world: bool,
    },
    Navigate(Navigation),
    Cycle {
        backward: bool,
    },
    Global,
    Edit(DraftEdit),
    Submit(Submit),
    Completed {
        operation: Id,
        result: Result<(), Code>,
    },
    Tick,
}

pub enum Effect {
    Snapshot,
    Update(Box<UpdateBody>),
    Edited(Result<Draft, Code>),
    Submitted(Result<Submission, Code>),

    Write {
        socket: Id,
        operation: Id,
        message: OutgoingMessage,
    },
    Open {
        operation: Id,
        target: Target,
    },
    Hide {
        operation: Id,
    },
    ReturnFocus,
    AutoAppear,
    Save(Navigation),
    InvalidNavigation,
}

struct Entry {
    row: Row,
    raw: String,
    target: Option<String>,
    dot: bool,
    unread: bool,
    mention: bool,
    jumpable: bool,
}

pub struct Chat {
    account: Id,
    active: bool,
    socket: Option<Id>,
    latest_socket: Option<Id>,
    offline: Option<Duration>,
    slept: bool,
    game: bool,
    server: bool,
    own_names: OwnNames,
    bridge: bool,
    sendable: BTreeSet<Channel>,
    revealed: BTreeSet<Channel>,
    in_world: bool,
    /// Stays without a world, because the player was typing in it.
    kept: Option<Channel>,
    /// Left without a world. It returns with the next one.
    away: Option<View>,
    layout: Layout,
    keywords: Vec<String>,
    message_sound: bool,
    notification_sound: bool,
    dots: bool,
    last_cue: Option<(Cue, Duration)>,
    /// Played since the player last saw the channel or conversation.
    cued: BTreeSet<(Channel, Option<String>, Cue)>,
    view: View,
    public: View,
    startup: bool,
    rows: VecDeque<Entry>,
    sequence: u64,
    last_peer: Option<String>,
    drafts: BTreeMap<View, String>,
    outbox: send::Outbox,
    operation: u64,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            account: Id(0),
            active: false,
            socket: None,
            latest_socket: None,
            offline: None,
            slept: false,
            game: false,
            server: false,
            own_names: OwnNames::default(),
            bridge: false,
            sendable: BTreeSet::new(),
            revealed: BTreeSet::new(),
            in_world: false,
            kept: None,
            away: None,
            layout: Layout::default(),
            keywords: Vec::new(),
            message_sound: false,
            notification_sound: false,
            dots: true,
            last_cue: None,
            cued: BTreeSet::new(),
            view: View::Combined,
            public: View::Combined,
            startup: true,
            rows: VecDeque::new(),
            sequence: 0,
            last_peer: None,
            drafts: BTreeMap::new(),
            outbox: send::Outbox::default(),
            operation: 0,
        }
    }
}

impl Chat {
    pub fn section(&self) -> Section {
        let mut dots = BTreeSet::new();
        let mut mentions = Vec::new();
        let mut unread = Vec::new();
        for entry in &self.rows {
            if entry.dot {
                dots.insert(entry.row.channel);
            }
            if entry.mention {
                mentions.push(entry.row.key);
            }
            if entry.unread {
                unread.push(entry.row.key);
            }
        }
        Section {
            view: self.view.clone(),
            dots: dots.into_iter().collect(),
            mentions,
            jump: self.jump(),
            unread,
            queued: self.outbox.len(),
            revealed: self.present_game_channels(),
        }
    }

    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        if let Event::Account { generation, active } = event {
            if generation < self.account || (generation == self.account && self.active == active) {
                return vec![];
            }
            let cancel = self.outbox.submitting();
            *self = Self {
                account: generation,
                active,
                game: self.game,
                operation: self.operation,
                latest_socket: self.latest_socket,
                ..Self::default()
            };
            let mut effects = vec![Effect::Snapshot];
            if cancel {
                effects.push(Effect::Submitted(Err(Code::Stale)));
            }
            return effects;
        }
        if let Event::Edit(DraftEdit { view, text }) = event {
            if !self.active || !self.valid(&view) || view == View::Inbox {
                return vec![Effect::Edited(Err(Code::Invalid))];
            }
            self.store(&view, &text);
            return vec![Effect::Edited(Ok(self.resolve(view, text).0))];
        }
        if matches!(event, Event::Tick) && self.outbox.len() == 0 {
            self.expire(now);
            return vec![];
        }
        let before = self.section();
        let mut effects = Vec::new();
        let time = now.mono;
        self.expire(now);
        match event {
            Event::Settings {
                layout,
                notifications,
                dots,
            } => {
                self.settings(*layout, notifications, dots, &mut effects);
            }
            Event::Connected {
                account,
                socket,
                own_name,
                playback,
            } if self.active
                && account == self.account
                && self.socket.is_none()
                && self.latest_socket.is_none_or(|s| s < socket) =>
            {
                self.socket = Some(socket);
                self.latest_socket = Some(socket);
                let offline = self
                    .offline
                    .take()
                    .is_some_and(|start| time.saturating_sub(start) > Duration::from_secs(30));
                if std::mem::take(&mut self.slept) || offline {
                    effects.push(notice(Code::MissedMessages));
                }
                if let Some(own) = own_name.filter(|n| !n.trim().is_empty())
                    && self.learn_name(&own, false, &mut effects)
                {
                    effects.push(Effect::Snapshot);
                }
                self.receive(time, playback, true, &mut effects);
                self.flush(time, &mut effects);
            }
            Event::Live { socket, message } if Some(socket) == self.socket => {
                self.receive(time, vec![message], false, &mut effects)
            }
            Event::Lost { socket } if Some(socket) == self.socket => {
                self.socket = None;
                self.offline = Some(time);
                self.sendable.clear();
                self.disconnect(&mut effects);
            }
            Event::Resumed => self.slept = self.socket.is_some() || self.offline.is_some(),
            Event::Game(running) => {
                self.game = running;
                if !running {
                    self.server = false;
                    self.clear_bridge();
                    self.set_in_world(false);
                    self.purge_server(&mut effects);
                }
            }
            Event::Bridge {
                socket,
                own_name,
                sendable,
                in_world,
            } if self.active && self.game && (socket.is_none() || socket == self.socket) => {
                self.clear_bridge();
                self.set_in_world(in_world);
                if let Some(own) = own_name.filter(|n| !n.trim().is_empty()) {
                    self.bridge = true;
                    if self.learn_name(&own, false, &mut effects) {
                        effects.insert(0, Effect::Snapshot);
                    }
                    if socket.is_some() {
                        for id in sendable.into_iter().filter(|c| c.needs_game_context()) {
                            self.sendable.insert(id);
                            self.reveal(id);
                        }
                    }
                }
            }
            Event::Navigate(nav) => self.navigate(nav, &mut effects),
            Event::Cycle { backward } => self.cycle(backward),
            Event::Global => self.go_global(),
            Event::Submit(input) => self.submit(now, input, &mut effects),
            Event::Completed { operation, result } => {
                self.complete(time, operation, result, &mut effects)
            }
            Event::Tick => self.flush(time, &mut effects),
            _ => {}
        }
        let after = self.section();
        if before != after && !effects.iter().any(|e| matches!(e, Effect::Snapshot)) {
            let index = usize::from(
                matches!(effects.first(), Some(Effect::Update(body)) if matches!(**body,UpdateBody::Feed{..})),
            );
            effects.insert(
                index,
                update(UpdateBody::State {
                    change: Change::Chat(after),
                }),
            );
        }
        effects
    }
    fn clear_bridge(&mut self) {
        self.bridge = false;
        self.sendable.clear();
    }
}
fn notice(code: Code) -> Effect {
    action(UiAction::Notice { code, verb: None })
}

fn update(body: UpdateBody) -> Effect {
    Effect::Update(Box::new(body))
}
fn action(value: UiAction) -> Effect {
    update(UpdateBody::Action { value })
}
fn reroute(value: Draft) -> Effect {
    update(UpdateBody::Draft { value })
}
