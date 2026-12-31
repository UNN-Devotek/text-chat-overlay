#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Show,
    Hide,
    Reset,
    Focus,
    Toggle,
    ClickThrough,
    AutoClickThrough,
    Login,
    StayOpen,
    CursorFix,
    PanelHide,
    Debug,
    Logs,
    Quit,
    SecondLaunch,
}

#[derive(Default, PartialEq, Eq)]
pub struct State {
    pub click_through: bool,
    pub automatic: bool,
    pub login: Option<bool>,
    /// None hides the entry.
    pub stay_open: Option<bool>,
    pub panel_hide: bool,
    pub debug: bool,
    /// The key that selects the composer. Empty without one.
    pub focus: String,
}

impl State {
    #[cfg(feature = "desktop")]
    fn focus_label(&self) -> String {
        match self.focus.as_str() {
            "" => "Focus to chat".to_owned(),
            key => format!("Focus to chat ({key})"),
        }
    }
}

#[cfg(feature = "desktop")]
mod native {
    use super::*;
    use crate::desktop::autostart;
    #[cfg(windows)]
    use crate::platform::windows::taskbar;
    use std::sync::Arc;
    use tauri::{
        AppHandle, Wry,
        menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
        tray::{TrayIcon, TrayIconBuilder},
    };

    pub type Dispatch = Arc<dyn Fn(Action) + Send + Sync>;

    pub fn close_requested(event: &tauri::WindowEvent, dispatch: &Dispatch) {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            dispatch(Action::Hide);
        }
    }

    pub fn single_instance(dispatch: Dispatch) -> tauri::plugin::TauriPlugin<Wry> {
        tauri_plugin_single_instance::init(move |app, _, _| {
            let dispatch = dispatch.clone();
            if app
                .run_on_main_thread(move || dispatch(Action::SecondLaunch))
                .is_err()
            {
                log::warn!("second launch recovery unavailable");
            }
        })
    }

    pub struct Tray {
        icon: TrayIcon,
        #[cfg(windows)]
        heading: String,
        /// The taskbar that shows the icon.
        #[cfg(windows)]
        taskbar: Option<taskbar::Taskbar>,
        menu: Menu<Wry>,
        focus: MenuItem<Wry>,
        always: CheckMenuItem<Wry>,
        auto: CheckMenuItem<Wry>,
        login: CheckMenuItem<Wry>,
        stay_open: CheckMenuItem<Wry>,
        stay_open_at: usize,
        #[cfg(target_os = "linux")]
        panel: CheckMenuItem<Wry>,
        debug: CheckMenuItem<Wry>,
    }

    impl Tray {
        pub fn install(app: &AppHandle, state: &State, dispatch: Dispatch) -> Option<Self> {
            Self::build(app, state, dispatch).ok()
        }

        /// Adds a missing icon again and returns whether the taskbar holds it. `tray-icon` reports
        /// no failed registration and tries again only when a new taskbar announces itself.
        #[cfg(windows)]
        pub fn check(&mut self) -> bool {
            let current = taskbar::current();
            if current.is_none() || current != self.taskbar {
                self.taskbar = current.filter(|_| self.is_registered() || self.register());
            }
            self.taskbar.is_some()
        }

        #[cfg(not(windows))]
        pub fn check(&mut self) -> bool {
            true
        }

        /// The shell refuses to change an icon that it does not hold.
        #[cfg(windows)]
        fn is_registered(&self) -> bool {
            self.icon.set_tooltip(Some(&self.heading)).is_ok()
        }

        #[cfg(windows)]
        fn register(&self) -> bool {
            let window = self
                .icon
                .with_inner_tray_icon(|icon| icon.window_handle() as isize);
            window.is_ok_and(|window| {
                taskbar::announce(window);
                self.is_registered()
            })
        }

        fn build(app: &AppHandle, state: &State, dispatch: Dispatch) -> tauri::Result<Self> {
            let info = app.package_info();
            let heading = format!("{} v{}", info.name, info.version);
            let menu = Menu::new(app)?;
            let item = |id: &str, label: &str, enabled| -> tauri::Result<_> {
                let entry = MenuItem::with_id(app, id, label, enabled, None::<&str>)?;
                menu.append(&entry)?;
                Ok(entry)
            };
            let separator = || menu.append(&PredefinedMenuItem::separator(app)?);
            let check = |id: &str, label: &str, value: Option<bool>| -> tauri::Result<_> {
                let entry = CheckMenuItem::with_id(
                    app,
                    id,
                    label,
                    value.is_some(),
                    value.unwrap_or_default(),
                    None::<&str>,
                )?;
                menu.append(&entry)?;
                Ok(entry)
            };
            item("heading", &heading, false)?;
            separator()?;
            item("show", "Show", true)?;
            item("hide", "Hide", true)?;
            item("reset", "Reset position and size", true)?;
            separator()?;
            let focus = item("focus", &state.focus_label(), true)?;
            let always = check(
                "always",
                "Click-through (always)",
                Some(state.click_through),
            )?;
            let auto = check(
                "auto",
                "Auto click-through (interactive on hover)",
                Some(state.automatic),
            )?;
            let login = check("login", autostart::LABEL, state.login)?;
            let stay_open_at = menu.items()?.len();
            let stay_open = CheckMenuItem::with_id(
                app,
                "stay_open",
                "Stay open without the game (moderators)",
                true,
                false,
                None::<&str>,
            )?;
            #[cfg(target_os = "linux")]
            let panel = {
                separator()?;
                item("linux", "Linux fixes", false)?;
                item("cursor", "Fix FO76 cursor lock (Wayland)", true)?;
                check(
                    "panel",
                    "Hide taskbar while in-game (KDE)",
                    Some(state.panel_hide),
                )?
            };
            separator()?;
            let debug = check("debug", "Debug logging (verbose)", Some(state.debug))?;
            item("logs", "Open log folder", true)?;
            separator()?;
            item("quit", "Quit", true)?;
            #[cfg(all(feature = "prod", windows))]
            let image = tauri::include_image!("icons/prod/32x32.png");
            #[cfg(all(feature = "prod", not(windows)))]
            let image = tauri::include_image!("icons/prod/tray.png");
            #[cfg(all(not(feature = "prod"), windows))]
            let image = tauri::include_image!("icons/dev/32x32.png");
            #[cfg(not(any(feature = "prod", windows)))]
            let image = tauri::include_image!("icons/dev/tray.png");
            let builder = TrayIconBuilder::new()
                .menu(&menu)
                .icon(image)
                .tooltip(&heading);
            #[cfg(windows)]
            let builder = {
                use std::sync::atomic::{AtomicBool, Ordering};
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
                let click = dispatch.clone();
                // The second press of a double click arrives as `DoubleClick` and another release.
                let repeated = AtomicBool::new(false);
                builder
                    .show_menu_on_left_click(false)
                    .on_tray_icon_event(move |_, event| match event {
                        TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        } => repeated.store(true, Ordering::Relaxed),
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } if !repeated.swap(false, Ordering::Relaxed) => click(Action::Toggle),
                        _ => {}
                    })
            };
            let sync_login = login.clone();
            let icon = builder
                .on_menu_event(move |_, event| {
                    dispatch(match event.id().as_ref() {
                        "show" => Action::Show,
                        "hide" => Action::Hide,
                        "reset" => Action::Reset,
                        "focus" => Action::Focus,
                        "always" => Action::ClickThrough,
                        "auto" => Action::AutoClickThrough,
                        "login" => {
                            if sync_login
                                .is_checked()
                                .and_then(|checked| sync_login.set_checked(!checked))
                                .is_err()
                            {
                                log::warn!("login menu refresh failed");
                            }
                            Action::Login
                        }
                        "stay_open" => Action::StayOpen,
                        "cursor" => Action::CursorFix,
                        "panel" => Action::PanelHide,
                        "debug" => Action::Debug,
                        "logs" => Action::Logs,
                        "quit" => Action::Quit,
                        _ => return,
                    });
                })
                .build(app)?;
            Ok(Self {
                icon,
                #[cfg(windows)]
                heading,
                #[cfg(windows)]
                taskbar: None,
                menu,
                focus,
                always,
                auto,
                login,
                stay_open,
                stay_open_at,
                #[cfg(target_os = "linux")]
                panel,
                debug,
            })
        }

        pub fn refresh(&self, state: &State) -> tauri::Result<()> {
            self.focus.set_text(state.focus_label())?;
            self.always.set_checked(state.click_through)?;
            self.auto.set_checked(state.automatic)?;
            self.login.set_enabled(state.login.is_some())?;
            self.login.set_checked(state.login.unwrap_or_default())?;
            let listed = self.menu.get("stay_open").is_some();
            match state.stay_open {
                Some(_) if !listed => self.menu.insert(&self.stay_open, self.stay_open_at)?,
                None if listed => self.menu.remove(&self.stay_open)?,
                _ => {}
            }
            self.stay_open
                .set_checked(state.stay_open.unwrap_or_default())?;
            #[cfg(target_os = "linux")]
            self.panel.set_checked(state.panel_hide)?;
            self.debug.set_checked(state.debug)
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            self.icon.app_handle().remove_tray_by_id(self.icon.id());
        }
    }
}

#[cfg(feature = "desktop")]
pub use native::*;
