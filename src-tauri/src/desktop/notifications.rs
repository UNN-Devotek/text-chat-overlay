#[derive(Clone, Copy)]
pub enum Notice {
    Setup { running: bool },
    Cursor,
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
            Self::Cursor => {
                "Select Fix FO76 cursor lock (Wayland) in the tray menu to fix mouse capture."
            }
        }
    }

    #[cfg(feature = "desktop")]
    pub fn show(self, app: &tauri::AppHandle) -> Result<(), crate::ipc::types::Code> {
        use tauri_plugin_notification::NotificationExt;
        let (id, title) = match self {
            Self::Setup { .. } => (1, "Setup complete"),
            Self::Cursor => (2, "Fallout 76 cursor lock"),
        };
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

#[cfg(feature = "desktop")]
pub fn listen(
    app: &tauri::AppHandle,
    dispatch: super::tray::Dispatch,
) -> Result<(), crate::ipc::types::Code> {
    use super::tray::Action;
    use tauri_plugin_notification::NotificationExt;
    let handle = app.clone();
    app.notification()
        .on_action(move |event| {
            if event.action_id() != "tap" {
                return;
            }
            let action = match event.notification().map(|n| n.id()) {
                Some(1) => Action::Focus,
                Some(2) => Action::CursorFix,
                _ => return,
            };
            let dispatch = dispatch.clone();
            if handle.run_on_main_thread(move || dispatch(action)).is_err() {
                log::warn!("notification action unavailable");
            }
        })
        .map_err(|_| crate::ipc::types::Code::Native)
}
