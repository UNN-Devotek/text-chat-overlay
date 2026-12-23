use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::DialogExt;

use crate::{
    ipc::types::Code,
    storage::installations::{Installation, validate},
};

/// Opens the native dialog and returns at once. `done` runs on a worker.
pub fn pick_game_folder<R: Runtime>(
    app: &AppHandle<R>,
    done: impl FnOnce(Result<Installation, Code>) + Send + 'static,
) {
    let mut dialog = app.dialog().file().set_title("Choose game folder");
    // Without a parent the overlay would cover the dialog.
    if let Some(overlay) = app.get_webview_window("overlay") {
        dialog = dialog.set_parent(&overlay);
    }
    dialog.pick_folder(move |picked| {
        tauri::async_runtime::spawn_blocking(move || {
            let folder = picked
                .ok_or(Code::Cancelled)
                .and_then(|picked| picked.into_path().map_err(|_| Code::Invalid));
            done(folder.and_then(|folder| validate(&folder).ok_or(Code::Invalid)));
        });
    });
}
