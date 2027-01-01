use std::{thread, time::Duration};

use super::{App, Event, Waiting, samplers::Samplers};
use crate::{account, bridge, desktop::shortcuts, platform::OverlayWindow, session, settings};

/// Longer than the desktop clean-up and the last save together.
const LIMIT: Duration = Duration::from_secs(12);

/// What the process still waits for before it exits.
pub(super) struct Closing {
    until: Duration,
    hooks_released: bool,
    account_asked: bool,
    account_quiesced: bool,
    desktop_restored: bool,
    exited: bool,
}

impl Closing {
    pub(super) fn deadline(&self) -> Option<Duration> {
        (!self.exited).then_some(self.until)
    }
}

impl App {
    pub(super) fn begin_closing(&mut self) {
        self.save_expanded_bounds();
        self.event(Event::Settings(settings::Event::Flush));
        self.closing = Some(Closing {
            until: self.now().mono + LIMIT,
            hooks_released: false,
            account_asked: false,
            account_quiesced: false,
            desktop_restored: false,
            exited: false,
        });
        self.waiting = Waiting::default();
        if self.surface.overlay().hide().is_err() {
            log::warn!("window not hidden");
        }
    }

    /// At the end of a session Windows stops the process without a regular quit.
    pub(super) fn save_at_exit(&mut self) {
        if self.closing.is_some() {
            return;
        }
        self.window(crate::window::Event::Shutdown);
        self.save_expanded_bounds();
        if let Some(write) = self.settings.unsaved()
            && write.save(self.profile.root()).is_err()
        {
            log::warn!("settings not saved");
        }
        // The old token can be invalid after a renewal, so a running save must end first.
        drop(self.credential_save.lock());
    }

    pub(super) fn stop_workers(&mut self) {
        self.samplers = Samplers::default();
        self.bridge(bridge::Event::Stop);
        self.session(session::Event::Shutdown);
    }

    pub(super) fn release_shortcuts(&mut self) {
        self.shortcuts(shortcuts::Event::Shutdown);
    }

    pub(super) fn restore_desktop(&mut self) {
        let Some(desktop) = self.desktop.take() else {
            return self.desktop_restored();
        };
        let poster = self.poster.clone();
        thread::spawn(move || {
            desktop.restore();
            poster.post(Event::DesktopRestored);
        });
    }

    pub(super) fn desktop_restored(&mut self) {
        if let Some(closing) = &mut self.closing {
            closing.desktop_restored = true;
        }
    }

    pub(super) fn shortcuts_idle(&mut self) {
        if let Some(closing) = &mut self.closing {
            closing.hooks_released = true;
        }
    }

    pub(super) fn account_quiesced(&mut self) {
        if let Some(closing) = &mut self.closing {
            closing.account_quiesced = true;
        }
    }

    /// The relay can renew the token until the connection ends, so the account closes after it.
    pub(super) fn finish_closing(&mut self) {
        let Some(closing) = &mut self.closing else {
            return;
        };
        if !self.link.is_open() && !std::mem::replace(&mut closing.account_asked, true) {
            self.account(account::Event::Quit);
        }
        let now = self.now().mono;
        let saved = self.settings.settled(now).is_some();
        let Some(closing) = &mut self.closing else {
            return;
        };
        let is_done =
            saved && closing.hooks_released && closing.account_quiesced && closing.desktop_restored;
        if closing.exited || !(is_done || now >= closing.until) {
            return;
        }
        closing.exited = true;
        if !is_done {
            log::warn!("closing before every step finished");
        }
        if self.surface.end_page().is_err() {
            log::warn!("page not ended");
        }
        log::logger().flush();
        self.integration.dispose();
        self.handle.exit(0);
    }
}
