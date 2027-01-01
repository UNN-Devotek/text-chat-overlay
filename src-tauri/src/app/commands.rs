use tauri::async_runtime;

use super::{App, Event, settings::Saved};
use crate::{
    account, chat,
    desktop::{documents, opener::Destination},
    ids::Id,
    ipc::{
        request::{Outcome, Reply, Request},
        types::{
            AccountOp, Code, Gesture, GestureMode, LinkOp, Measurement, Panel, PanelOp,
            PointerMode, PreferenceOp, SurfaceOp,
        },
    },
    lifecycle, session,
    settings::{self, model::Bounds},
    window,
};

/// Who asked for a link.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Opened {
    Command(Id),
    /// An operation of chat, such as a lookup.
    Chat(Id),
}

impl App {
    pub(super) fn request(&mut self, generation: Option<Id>, request: Request) {
        if self.closing.is_some() {
            return;
        }
        if generation.is_some_and(|generation| generation != self.account_generation) {
            request.refuse(Code::Stale);
            return;
        }
        match request {
            Request::Subscribe(sink, reply) => {
                log::info!("page subscribed");
                self.stream.attach(sink);
                self.snapshot();
                reply.send(Ok(()));
            }
            Request::Account(op, reply) => self.account_command(op, reply),
            Request::BridgeMode(op, reply) => self.bridge_mode(op, reply),
            Request::Panel(op, reply) => self.panel(op, reply),
            Request::Preferences(op, reply) => self.preferences(op, reply),
            Request::Binding(op, reply) => self.binding(op, reply),
            Request::Navigate(navigation, reply) => self.navigate(navigation, reply),
            Request::Draft(edit, reply) => self.edit_draft(edit, reply),
            Request::Submit(submit, reply) => self.submit(submit, reply),
            Request::Surface(op, reply) => self.surface_command(op, reply),
            Request::Layout(measurement, reply) => self.layout(measurement, reply),
            Request::Gesture(gesture, reply) => self.gesture(gesture, reply),
            Request::OpenLink(op, reply) => self.open_link(op, reply),
        }
    }

    fn account_command(&mut self, op: AccountOp, reply: Reply<()>) {
        let request = self.next_id();
        self.waiting.account.insert(request, reply);
        let is_retry = op == AccountOp::Retry;
        self.account(account::Event::Op { request, op });
        if is_retry {
            self.session(session::Event::Retry);
        }
    }

    fn panel(&mut self, op: PanelOp, reply: Reply<()>) {
        match op {
            PanelOp::OpenSettings => {
                self.lifecycle(lifecycle::Event::Panel(Panel::Settings));
                reply.send(Ok(()));
            }
            PanelOp::OpenAccount => {
                self.lifecycle(lifecycle::Event::Panel(Panel::Account));
                reply.send(Ok(()));
            }
            PanelOp::Close => {
                self.lifecycle(lifecycle::Event::Panel(Panel::None));
                self.change(settings::Event::Flush, Saved::new(reply));
            }
            PanelOp::Finish => {
                let saved = Saved::finishing_setup(reply);
                self.change(settings::Event::Finish, saved);
            }
        }
    }

    fn preferences(&mut self, op: PreferenceOp, reply: Reply<()>) {
        let preset = matches!(op, PreferenceOp::SavePreset { .. });
        if preset {
            self.store_bounds(self.window.current_bounds());
        }
        self.change(settings::Event::Preference(op), Saved::new(reply));
        if preset {
            self.save_expanded_bounds();
        }
    }

    fn surface_command(&mut self, op: SurfaceOp, reply: Reply<Option<Bounds>>) {
        use SurfaceOp::*;
        match op {
            Size { width, height } => {
                self.waiting.sizes.push_back(reply);
                self.window(window::Event::Size { width, height });
                return;
            }
            Hide => self.lifecycle(lifecycle::Event::Hide),
            Quit => self.lifecycle(lifecycle::Event::Quit),
            Minimize => self.window(window::Event::Minimize),
            ToggleMaximize => self.window(window::Event::ToggleMaximize),
            ReturnFocus => self.window(window::Event::ReturnFocus),
            Expand => self.window(window::Event::Expand),
            StartWithSystem { enabled } => self.start_with_system(enabled),
            ClickThrough { enabled } => {
                let mode = if enabled {
                    PointerMode::Manual
                } else {
                    PointerMode::Normal
                };
                self.window(window::Event::Pointer(mode));
            }
            Settled { generation } => self.window(window::Event::Settled(generation)),
            Collapse { height } => match collapsed_height(height) {
                Some(height) => self.window(window::Event::Collapse(height)),
                None => return reply.send(Err(Code::Invalid.into())),
            },
        }
        reply.send(Ok(None));
    }

    fn layout(&mut self, measurement: Measurement, reply: Reply<()>) {
        self.window(window::Event::Layout(measurement));
        reply.send(Ok(()));
    }

    fn gesture(&mut self, gesture: Gesture, reply: Reply<Option<GestureMode>>) {
        let begins = matches!(gesture, Gesture::Begin { .. });
        self.presentation.begun = None;
        self.window(window::Event::Gesture(gesture));
        let mode = self.presentation.begun.take();
        reply.send(match (begins, mode) {
            (true, None) => Err(Code::Denied.into()),
            (_, mode) => Ok(mode),
        });
    }

    fn open_link(&mut self, op: LinkOp, reply: Reply<()>) {
        let address = match op {
            LinkOp::Chat { key, span } => self.chat.link(key, span).map(str::to_owned),
            LinkOp::App { target } => chat::page(&target),
            LinkOp::Documents => return self.open_documents(reply),
        };
        let Some(address) = address else {
            reply.send(Err(Code::Invalid.into()));
            return;
        };
        let link = Opened::Command(self.next_id());
        self.waiting.links.insert(link, reply);
        self.open(address, link);
    }

    fn open_documents(&mut self, reply: Reply<()>) {
        let link = Opened::Command(self.next_id());
        self.waiting.links.insert(link, reply);
        let profile = self.profile.root().to_owned();
        self.poster
            .work(move || Event::LinkOpened(link, documents::open(&profile)));
    }

    pub(super) fn open(&self, address: String, link: Opened) {
        let poster = self.poster.clone();
        async_runtime::spawn_blocking(move || {
            let result = Destination::new(&address).and_then(Destination::open);
            poster.post(Event::LinkOpened(link, result));
        });
    }

    pub(super) fn link_opened(&mut self, link: Opened, result: Result<(), Code>) {
        match link {
            Opened::Command(_) => {
                if let Some(reply) = self.waiting.links.remove(&link) {
                    reply.send(result.map_err(Into::into));
                }
            }
            Opened::Chat(operation) => self.chat(chat::Event::Completed { operation, result }),
        }
    }
}

fn collapsed_height(height: f64) -> Option<u32> {
    (height.is_finite() && (0.0..=f64::from(u32::MAX)).contains(&height))
        .then(|| height.ceil() as u32)
}

impl Request {
    fn refuse(self, code: Code) {
        fn answer<T>(reply: Reply<T>, code: Code) {
            let outcome: Outcome<T> = Err(code.into());
            reply.send(outcome);
        }
        match self {
            Self::Subscribe(_, reply)
            | Self::Account(_, reply)
            | Self::Panel(_, reply)
            | Self::Preferences(_, reply)
            | Self::Binding(_, reply)
            | Self::Navigate(_, reply)
            | Self::Layout(_, reply)
            | Self::OpenLink(_, reply) => answer(reply, code),
            Self::BridgeMode(_, reply) => answer(reply, code),
            Self::Draft(_, reply) => answer(reply, code),
            Self::Submit(_, reply) => answer(reply, code),
            Self::Surface(_, reply) => answer(reply, code),
            Self::Gesture(_, reply) => answer(reply, code),
        }
    }
}
