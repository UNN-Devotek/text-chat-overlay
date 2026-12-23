use super::{App, Event};
use crate::{
    desktop::shortcuts,
    diagnostics,
    ipc::{
        request::Reply,
        types::{Code, Fault, PreferenceOp},
    },
    lifecycle,
    settings::{self, Effect},
    window,
};

/// A command whose answer waits until the change is on disk.
pub(super) struct Saved {
    reply: Reply<()>,
    finishes_setup: bool,
}

impl Saved {
    pub(super) fn new(reply: Reply<()>) -> Self {
        Self {
            reply,
            finishes_setup: false,
        }
    }

    pub(super) fn finishing_setup(reply: Reply<()>) -> Self {
        Self {
            reply,
            finishes_setup: true,
        }
    }
}

impl App {
    pub(super) fn change(&mut self, event: settings::Event, saved: Saved) {
        match self.settings(event) {
            Ok(()) => {
                self.waiting.saved.push(saved);
                self.answer_saved();
            }
            Err(fault) => saved.reply.send(Err(fault)),
        }
    }

    pub(super) fn settings(&mut self, event: settings::Event) -> Result<(), Fault> {
        let from_shortcuts = matches!(event, settings::Event::Binding(_));
        let needed_setup = self.needs_setup();
        let now = self.now();
        let mut result = Ok(());
        for effect in self.settings.handle(now, event) {
            match effect {
                Effect::Save(id, write) => {
                    let folder = self.profile.root().to_owned();
                    self.poster.work(move || {
                        Event::Settings(settings::Event::Written(id, write.save(&folder)))
                    });
                }
                Effect::Recall(bounds) => self.window(window::Event::Preset(bounds)),
                Effect::Rejected(fault) => result = Err(fault),
            }
        }
        self.share_chat_settings();
        self.share_shortcuts(from_shortcuts);
        self.answer_saved();
        if !needed_setup && self.needs_setup() {
            self.lifecycle(lifecycle::Event::Setup(true));
        }
        result
    }

    /// Only the first setup needs every step. Later a usable account is enough.
    pub(super) fn leave_setup(&mut self) {
        if self.account.has_credential() && !self.needs_setup() {
            self.lifecycle(lifecycle::Event::Setup(false));
        }
    }

    pub(super) fn needs_setup(&self) -> bool {
        let setup = &self.settings.settings().setup;
        // Without a usable settings file no choice of the setup can be stored.
        !self.settings.is_blocked() && (!setup.onboarded || setup.signed_out)
    }

    /// The shortcut manager already uses a binding that it committed.
    fn share_shortcuts(&mut self, from_shortcuts: bool) {
        let shortcuts = &self.settings.settings().shortcuts;
        if self.shared_shortcuts == *shortcuts {
            return;
        }
        self.shared_shortcuts = shortcuts.clone();
        if !from_shortcuts {
            let shortcuts = Box::new(shortcuts.clone());
            self.shortcuts(shortcuts::Event::Reload(shortcuts));
        }
        self.set_shortcut_scope(self.shortcut_scope);
    }

    fn answer_saved(&mut self) {
        if self.waiting.saved.is_empty() {
            return;
        }
        let Some(result) = self.settings.settled(self.now().mono) else {
            return;
        };
        for saved in std::mem::take(&mut self.waiting.saved) {
            // The player can sign out before the write ends.
            if saved.finishes_setup && result.is_ok() && !self.needs_setup() {
                self.lifecycle(lifecycle::Event::Setup(false));
            }
            saved.reply.send(result.map_err(Into::into));
        }
    }

    pub(super) fn save_expanded_bounds(&mut self) {
        self.store_bounds(self.window.expanded_bounds());
    }

    pub(super) fn store_bounds(&mut self, bounds: settings::model::Bounds) {
        self.event(Event::Settings(settings::Event::ExpandedBounds(bounds)));
    }

    pub(super) fn recall(&mut self, slot: u8) {
        let recall = PreferenceOp::RecallPreset {
            slot: u32::from(slot),
        };
        if self.settings(settings::Event::Preference(recall)).is_err() {
            self.notice(Code::Unavailable);
        }
    }

    pub(super) fn change_desktop(&mut self, change: impl FnOnce(&mut settings::model::Desktop)) {
        let mut desktop = self.settings.settings().desktop;
        change(&mut desktop);
        self.event(Event::Settings(settings::Event::Desktop(desktop)));
        diagnostics::set_debug(desktop.debug_logging);
    }
}
