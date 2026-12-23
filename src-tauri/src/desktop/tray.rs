#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Show,
    Hide,
    Focus,
    Toggle,
    ClickThrough,
    AutoClickThrough,
    Login,
    CursorFix,
    PanelHide,
    Debug,
    Logs,
    Quit,
    SecondLaunch,
}

#[derive(Default, Clone, Copy)]
pub struct State {
    pub click_through: bool,
    pub automatic: bool,
    pub login: Option<bool>,
    pub panel_hide: bool,
    pub debug: bool,
}

impl State {
    pub fn toggle(&mut self, action: Action) {
        match action {
            Action::ClickThrough => {
                self.automatic = false;
                self.click_through = !self.click_through;
            }
            Action::AutoClickThrough => {
                self.automatic = !self.automatic;
                self.click_through = false;
            }
            Action::PanelHide => self.panel_hide = !self.panel_hide,
            Action::Debug => self.debug = !self.debug,
            _ => {}
        }
    }
}

#[cfg(feature = "desktop")]
mod native {
    use super::*;
    use std::sync::Arc;
    use tauri::{
        AppHandle, Wry,
        menu::{CheckMenuItem, Menu, MenuItem},
        tray::{TrayIcon, TrayIconBuilder},
    };

    pub type Dispatch = Arc<dyn Fn(Action) + Send + Sync>;

    pub fn close_requested(event: &tauri::WindowEvent, quitting: bool, dispatch: &Dispatch) {
        if !quitting && let tauri::WindowEvent::CloseRequested { api, .. } = event {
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
        always: CheckMenuItem<Wry>,
        auto: CheckMenuItem<Wry>,
        login: CheckMenuItem<Wry>,
        #[cfg(target_os = "linux")]
        panel: CheckMenuItem<Wry>,
        debug: CheckMenuItem<Wry>,
    }

    impl Tray {
        pub fn install(app: &AppHandle, state: State, dispatch: Dispatch) -> Option<Self> {
            Self::build(app, state, dispatch)
                .map_err(|_| log::warn!("tray unavailable"))
                .ok()
        }

        fn build(app: &AppHandle, state: State, dispatch: Dispatch) -> tauri::Result<Self> {
            let info = app.package_info();
            let heading = format!("{} v{}", info.name, info.version);
            let menu = Menu::new(app)?;
            let item = |id: &str, label: &str, enabled| {
                menu.append(&MenuItem::with_id(app, id, label, enabled, None::<&str>)?)
            };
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
            item("show", "Show", true)?;
            item("hide", "Hide", true)?;
            item("focus", "Focus to chat", true)?;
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
            let login = check("login", "Start at login", state.login)?;
            #[cfg(target_os = "linux")]
            let panel = {
                item("linux", "Linux fixes", false)?;
                item("cursor", "Fix FO76 cursor lock (Wayland)", true)?;
                check(
                    "panel",
                    "Hide taskbar while in-game (KDE)",
                    Some(state.panel_hide),
                )?
            };
            let debug = check("debug", "Debug logging (verbose)", Some(state.debug))?;
            item("logs", "Open log folder", true)?;
            item("quit", "Quit", true)?;
            #[cfg(feature = "prod")]
            let image = tauri::include_image!("icons/prod/16x16.png");
            #[cfg(not(feature = "prod"))]
            let image = tauri::include_image!("icons/dev/16x16.png");
            let builder = TrayIconBuilder::new()
                .menu(&menu)
                .icon(image)
                .tooltip(heading);
            #[cfg(windows)]
            let builder = {
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
                let click = dispatch.clone();
                builder
                    .show_menu_on_left_click(false)
                    .on_tray_icon_event(move |_, event| {
                        if matches!(
                            event,
                            TrayIconEvent::Click {
                                button: MouseButton::Left,
                                button_state: MouseButtonState::Up,
                                ..
                            }
                        ) {
                            click(Action::Toggle);
                        }
                    })
            };
            let sync_login = login.clone();
            let icon = builder
                .on_menu_event(move |_, event| {
                    dispatch(match event.id().as_ref() {
                        "show" => Action::Show,
                        "hide" => Action::Hide,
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
                always,
                auto,
                login,
                #[cfg(target_os = "linux")]
                panel,
                debug,
            })
        }

        pub fn refresh(&self, state: State) -> tauri::Result<()> {
            self.always.set_checked(state.click_through)?;
            self.auto.set_checked(state.automatic)?;
            self.login.set_enabled(state.login.is_some())?;
            self.login.set_checked(state.login.unwrap_or_default())?;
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_and_always_are_exclusive() {
        let mut state = State {
            click_through: true,
            ..State::default()
        };
        state.toggle(Action::AutoClickThrough);
        assert!(state.automatic && !state.click_through);
        state.toggle(Action::AutoClickThrough);
        assert!(!state.automatic && !state.click_through);
        state.toggle(Action::AutoClickThrough);
        state.toggle(Action::ClickThrough);
        assert!(state.click_through && !state.automatic);
    }
}
