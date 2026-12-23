use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            for window in app.webview_windows().values() {
                window.set_title(&app.package_info().name)?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run overlay");
}
