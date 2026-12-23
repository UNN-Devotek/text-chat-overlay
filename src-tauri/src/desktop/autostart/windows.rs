use auto_launch::{AutoLaunchBuilder, WindowsEnableMode};

pub(super) use auto_launch::AutoLaunch as Login;

pub(super) fn login(app: &tauri::AppHandle) -> Option<Login> {
    AutoLaunchBuilder::new()
        .set_app_name(&app.package_info().name)
        .set_app_path(std::env::current_exe().ok()?.to_str()?)
        // An elevated run must not register the app for every user of the PC.
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .build()
        .ok()
}
