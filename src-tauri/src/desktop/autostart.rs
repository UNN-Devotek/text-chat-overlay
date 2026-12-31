#[cfg(all(feature = "desktop", target_os = "linux"))]
mod linux;
#[cfg(all(feature = "desktop", windows))]
mod windows;

#[cfg(all(feature = "desktop", target_os = "linux"))]
pub use linux::program;
#[cfg(all(feature = "desktop", target_os = "linux"))]
use linux::{is_refused, login};
#[cfg(all(feature = "desktop", windows))]
use windows::{is_refused, login};

/// The name of the choice in the tray menu.
pub const LABEL: &str = if cfg!(windows) {
    "Start with Windows"
} else {
    "Start with Linux"
};

#[cfg(feature = "desktop")]
fn can_register(_app: &tauri::AppHandle) -> bool {
    use tauri::utils::{config::BundleType, platform::bundle_type};
    if crate::config::PORTABLE || cfg!(debug_assertions) {
        return false;
    }
    match bundle_type() {
        #[cfg(windows)]
        Some(BundleType::Msi | BundleType::Nsis) => true,
        #[cfg(target_os = "linux")]
        Some(BundleType::Deb) => true,
        #[cfg(target_os = "linux")]
        Some(BundleType::AppImage) => {
            use tauri::Manager;
            let image = _app.env().appimage.map(std::path::PathBuf::from);
            image
                .is_some_and(|path| path.is_absolute() && path.to_str().is_some() && path.is_file())
        }
        _ => false,
    }
}

/// The player can also turn the entry off in the system. Only a `request` in the overlay turns it on again.
#[cfg(feature = "desktop")]
pub fn reconcile(
    app: &tauri::AppHandle,
    saved: Option<bool>,
    request: bool,
) -> Result<Option<bool>, crate::ipc::types::Code> {
    use crate::ipc::types::Code;
    if !can_register(app) {
        return Ok(None);
    }
    let enabled = saved.unwrap_or(true);
    let login = login(app).ok_or(Code::Native)?;
    if enabled && !request && is_refused(app) {
        return Ok(Some(false));
    }
    if enabled {
        login.enable().map_err(|_| Code::Native)?;
    } else if login.is_enabled().map_err(|_| Code::Native)? {
        login.disable().map_err(|_| Code::Native)?;
    }
    if login.is_enabled().map_err(|_| Code::Native)? != enabled {
        return Err(Code::Native);
    }
    Ok(Some(enabled))
}
