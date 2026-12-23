use tauri::Manager;

use crate::{
    ids::Id,
    ipc::{
        commands,
        request::{Reply, Request},
    },
};

pub fn request(_generation: Option<Id>, _request: Request) {
    todo!()
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(commands::handle)
        .setup(|app| {
            for window in app.webview_windows().values() {
                window.set_title(&app.package_info().name)?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run overlay");
}
