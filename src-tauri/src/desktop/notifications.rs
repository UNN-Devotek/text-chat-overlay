#[derive(Clone, Copy)]
pub enum Notice {
    Setup {
        running: bool,
    },
    Cursor,
    GameRequired,
    /// The outcome of a repair.
    CursorRepair(&'static str),
    /// The desktop refuses to keep the chat above the game.
    Stacking,
}

impl Notice {
    pub fn body(self) -> &'static str {
        match self {
            Self::Setup { running: true } => {
                "Fallout 76 is already running. The chat overlay is active in-game."
            }
            Self::Setup { running: false } => {
                "Launch Fallout 76 and the chat overlay will appear automatically."
            }
            Self::CursorRepair(outcome) => outcome,
            Self::Stacking => {
                "The game can cover the chat. Add a window rule to your desktop that keeps the chat \
                 above other windows. Guide and licenses in the settings has one for KDE."
            }
            Self::GameRequired => "Launch Fallout 76 to open the overlay.",
            Self::Cursor => {
                "Select Fix FO76 cursor lock (Wayland) in the tray menu to fix mouse capture."
            }
        }
    }

    #[cfg(any(feature = "desktop", test))]
    fn identity(self) -> (i32, &'static str) {
        match self {
            Self::Setup { .. } => (1, "Setup complete"),
            Self::Cursor => (2, "Fallout 76 cursor lock"),
            Self::GameRequired => (3, "Game required"),
            Self::CursorRepair(_) => (4, "Fallout 76 cursor lock"),
            Self::Stacking => (5, "Chat behind the game"),
        }
    }

    #[cfg(feature = "desktop")]
    pub fn show(self, app: &tauri::AppHandle) -> Result<(), crate::ipc::types::Code> {
        use tauri_plugin_notification::NotificationExt;
        let (id, title) = self.identity();
        let notice = app.notification().builder();
        #[cfg(target_os = "linux")]
        let notice = match &app.config().main_binary_name {
            Some(icon) => notice.icon(icon),
            None => notice,
        };
        notice
            .id(id)
            .title(format!("{} — {title}", app.package_info().name))
            .body(self.body())
            .show()
            .map_err(|_| crate::ipc::types::Code::Native)
    }
}

#[cfg(any(feature = "desktop", test))]
fn click_action(id: i32) -> Option<super::tray::Action> {
    use super::tray::Action;
    match id {
        1 => Some(Action::Focus),
        2 => Some(Action::CursorFix),
        _ => None,
    }
}

#[cfg(feature = "desktop")]
pub fn listen(
    app: &tauri::AppHandle,
    dispatch: super::tray::Dispatch,
) -> Result<(), crate::ipc::types::Code> {
    use tauri_plugin_notification::NotificationExt;
    let handle = app.clone();
    app.notification()
        .on_action(move |event| {
            if event.action_id() != "tap" {
                return;
            }
            let Some(action) = event.notification().and_then(|n| click_action(n.id())) else {
                return;
            };
            let dispatch = dispatch.clone();
            if handle.run_on_main_thread(move || dispatch(action)).is_err() {
                log::warn!("notification action unavailable");
            }
        })
        .map_err(|_| crate::ipc::types::Code::Native)
}

#[cfg(test)]
#[test]
fn game_required_has_no_activation() {
    let notice = Notice::GameRequired;
    assert_eq!(notice.body(), "Launch Fallout 76 to open the overlay.");
    assert_eq!(click_action(notice.identity().0), None);
}
