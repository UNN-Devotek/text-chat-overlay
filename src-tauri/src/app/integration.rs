use std::sync::Arc;

use tauri::AppHandle;

use super::{App, Event};
use crate::{
    desktop::{
        autostart,
        notifications::{self, Notice},
        opener,
        tray::{Action, State, Tray},
    },
    ipc::types::{Change, Code, PointerMode, PreferenceOp},
    lifecycle,
    settings::{
        self, bindings,
        model::{Action as Shortcut, BindingTarget},
    },
    window,
};

/// Tray, notifications and the start with the system.
#[derive(Default)]
pub(super) struct Integration {
    tray: Option<Tray>,
    tray_shown: bool,
    /// None when the menu can differ from the state.
    shown: Option<State>,
    /// None where the package cannot start with the system.
    login: Option<bool>,
    login_pending: bool,
    #[cfg(target_os = "linux")]
    repairs_cursor: bool,
}

impl Integration {
    pub(super) fn install(app: &AppHandle) -> Self {
        let tray = Tray::install(app, &State::default(), dispatch());
        if notifications::listen(app, dispatch()).is_err() {
            log::warn!("notification clicks unavailable");
        }
        let mut integration = Self {
            tray,
            ..Self::default()
        };
        if !integration.check_tray() {
            log::warn!("tray unavailable");
        }
        integration
    }

    pub(super) fn has_tray(&self) -> bool {
        self.tray_shown
    }

    pub(super) fn login(&self) -> Option<bool> {
        self.login
    }

    fn check_tray(&mut self) -> bool {
        self.tray_shown = self.tray.as_mut().is_some_and(Tray::check);
        self.tray_shown
    }

    pub(super) fn dispose(&mut self) {
        self.tray = None;
    }
}

pub(super) fn dispatch() -> crate::desktop::tray::Dispatch {
    Arc::new(|action| super::post(Event::Tray(action)))
}

impl App {
    pub(super) fn tray(&mut self, action: Action) {
        let pointer = self.window.pointer_mode();
        let toggled = |mode| match pointer == mode {
            true => PointerMode::Normal,
            false => mode,
        };
        match action {
            Action::Show => self.lifecycle(lifecycle::Event::TrayShow),
            Action::Hide => self.lifecycle(lifecycle::Event::Hide),
            Action::Reset => {
                self.window(window::Event::Reset);
                self.lifecycle(lifecycle::Event::TrayShow);
            }
            Action::Focus => self.lifecycle(lifecycle::Event::Focus),
            Action::Toggle => self.lifecycle(lifecycle::Event::Toggle),
            Action::SecondLaunch => self.lifecycle(lifecycle::Event::SecondLaunch),
            Action::Quit => self.lifecycle(lifecycle::Event::Quit),
            Action::ClickThrough => {
                self.window(window::Event::Pointer(toggled(PointerMode::Manual)));
            }
            Action::AutoClickThrough => {
                self.window(window::Event::Pointer(toggled(PointerMode::Automatic)));
            }
            Action::Login => {
                if let Some(enabled) = self.integration.login {
                    self.start_with_system(!enabled);
                }
            }
            Action::StayOpen => {
                let change = Change::StayOpen(!self.stay_open());
                self.event(Event::Settings(settings::Event::Preference(
                    PreferenceOp::Edit { change },
                )));
            }
            Action::PanelHide => {
                self.change_desktop(|desktop| desktop.kde_panel_hide_in_game ^= true);
            }
            Action::Debug => self.change_desktop(|desktop| desktop.debug_logging ^= true),
            Action::CursorFix => self.repair_cursor(),
            Action::Logs => {
                let logs = self.profile.logs().to_owned();
                tauri::async_runtime::spawn_blocking(move || {
                    if opener::open_folder(&logs).is_err() {
                        log::warn!("log folder not opened");
                    }
                });
            }
        }
        // The system changes the check mark of a selected entry itself.
        self.integration.shown = None;
    }

    pub(super) fn start_with_system(&mut self, enabled: bool) {
        if self.integration.login.is_some() && !self.integration.login_pending {
            self.integration.login_pending = true;
            self.apply_login(Some(enabled));
        }
    }

    pub(super) fn check_tray(&mut self) {
        let shown = self.integration.has_tray();
        if self.integration.check_tray() == shown {
            return;
        }
        match shown {
            true => log::warn!("tray unavailable"),
            false => log::info!("tray available"),
        }
        self.lifecycle(lifecycle::Event::Tray(!shown));
    }

    fn stay_open(&self) -> bool {
        self.settings
            .settings()
            .layout()
            .is_some_and(|layout| layout.stay_open)
    }

    /// Before the first answer of the relay the saved choice counts. Only a moderator can make it.
    pub(super) fn update_residency(&mut self) {
        let resident = self.stay_open() && self.session.moderator() != Some(false);
        self.lifecycle(lifecycle::Event::Resident(resident));
    }

    pub(super) fn refresh_tray(&mut self) {
        let settings = self.settings.settings();
        let desktop = settings.desktop;
        let focus = BindingTarget::Action(Shortcut::Focus);
        let pointer = self.window.pointer_mode();
        let state = State {
            click_through: pointer == PointerMode::Manual,
            automatic: pointer == PointerMode::Automatic,
            login: self.integration.login,
            stay_open: self
                .session
                .projection()
                .moderator
                .then(|| self.stay_open()),
            panel_hide: desktop.kde_panel_hide_in_game,
            debug: desktop.debug_logging,
            focus: bindings::all(&settings.shortcuts)
                .find_map(|(target, key)| (target == focus).then_some(key))
                .unwrap_or_default()
                .replace("CommandOrControl", "Ctrl"),
        };
        if self.integration.shown.as_ref() == Some(&state) {
            return;
        }
        if let Some(tray) = &self.integration.tray
            && tray.refresh(&state).is_err()
        {
            log::warn!("tray refresh failed");
        }
        self.integration.shown = Some(state);
    }

    pub(super) fn apply_login(&self, saved: Option<bool>) {
        let app = self.handle.clone();
        let request = self.integration.login_pending;
        self.poster
            .work(move || Event::LoginApplied(autostart::reconcile(&app, saved, request)));
    }

    pub(super) fn login_applied(&mut self, result: Result<Option<bool>, Code>) {
        let changed = std::mem::take(&mut self.integration.login_pending);
        match result {
            Ok(login) => {
                self.integration.login = login;
                let is_first =
                    login == Some(true) && self.settings.settings().desktop.auto_launch.is_none();
                if changed && login.is_some() || is_first {
                    self.change_desktop(|desktop| desktop.auto_launch = login);
                }
            }
            Err(code) => {
                log::warn!("start with the system not changed");
                self.notice(code);
            }
        }
        self.integration.shown = None;
    }

    /// Blocks for up to a second on some desktops, so it runs on a worker.
    pub(super) fn show_notice(&self, notice: Notice) {
        let app = self.handle.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if notice.show(&app).is_err() {
                log::warn!("notification not shown");
            }
        });
    }
}

#[cfg(target_os = "linux")]
mod cursor {
    use std::path::PathBuf;

    use super::*;
    use crate::{
        app::native,
        platform::linux::cursor_lock::{self, RepairOutcome},
        storage::installations,
    };

    impl App {
        /// Offers the repair once, after a game exit on Wayland.
        pub(in crate::app) fn offer_cursor_repair(&mut self) {
            if !self.host_session.wayland || self.settings.settings().desktop.cursor_lock_prompted {
                return;
            }
            let poster = self.poster.clone();
            tauri::async_runtime::spawn_blocking(move || {
                if let Some(lock) = cursor_lock::inspect(&libraries()) {
                    let missing = !lock.is_complete();
                    poster.post(Event::CursorInspected { missing });
                }
            });
        }

        pub(in crate::app) fn cursor_inspected(&mut self, missing: bool) {
            self.change_desktop(|desktop| desktop.cursor_lock_prompted = true);
            if missing {
                self.show_notice(Notice::Cursor);
            }
        }

        pub(in crate::app) fn repair_cursor(&mut self) {
            if std::mem::replace(&mut self.integration.repairs_cursor, true) {
                return;
            }
            self.poster.work(|| {
                let mut detector = native::detector();
                let outcome = cursor_lock::repair(&libraries(), &mut detector);
                Event::CursorRepaired(describe(outcome))
            });
        }

        pub(in crate::app) fn cursor_repaired(&mut self, result: &'static str) {
            self.integration.repairs_cursor = false;
            self.show_notice(Notice::CursorRepair(result));
        }
    }

    fn libraries() -> Vec<PathBuf> {
        installations::steam_libraries(&installations::steam_roots())
    }

    fn describe(outcome: RepairOutcome) -> &'static str {
        match outcome {
            RepairOutcome::Applied => "The cursor lock fix is applied. Start Fallout 76 again.",
            RepairOutcome::GameRunning => "Close Fallout 76 first, then try again.",
            RepairOutcome::NoProtontricks => "Install protontricks first, then try again.",
            RepairOutcome::NoPrefix => "Start Fallout 76 once through Steam, then try again.",
            RepairOutcome::Partial => "Only a part of the fix is applied. Try again.",
            RepairOutcome::Failed => "The fix failed. Your game files are unchanged.",
        }
    }
}

#[cfg(windows)]
impl App {
    pub(super) fn offer_cursor_repair(&mut self) {}

    /// The Windows tray has no such entry.
    fn repair_cursor(&mut self) {}
}
