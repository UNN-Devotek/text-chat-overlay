#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    Installed,
    ManagedImage,
    StandaloneImage,
    Unsupported,
}

impl Package {
    pub fn desired(self, saved: Option<bool>) -> Option<bool> {
        match self {
            Self::Unsupported => None,
            Self::Installed | Self::ManagedImage => Some(saved.unwrap_or(true)),
            Self::StandaloneImage => Some(saved.unwrap_or(false)),
        }
    }
}

#[cfg(feature = "desktop")]
pub fn detect(_app: &tauri::AppHandle) -> Package {
    use tauri::utils::{config::BundleType, platform::bundle_type};
    if crate::config::PORTABLE || cfg!(debug_assertions) {
        return Package::Unsupported;
    }
    match bundle_type() {
        #[cfg(windows)]
        Some(BundleType::Msi | BundleType::Nsis) => Package::Installed,
        #[cfg(target_os = "linux")]
        Some(BundleType::Deb) => Package::Installed,
        #[cfg(target_os = "linux")]
        Some(BundleType::AppImage) => {
            use tauri::Manager;
            let Some(image) = _app
                .env()
                .appimage
                .map(std::path::PathBuf::from)
                .filter(|p| p.is_absolute() && p.to_str().is_some() && p.is_file())
            else {
                return Package::Unsupported;
            };
            if image.with_file_name(".tco-version").is_file() {
                Package::ManagedImage
            } else {
                Package::StandaloneImage
            }
        }
        _ => Package::Unsupported,
    }
}

/// The path of an AppImage is its file, not the mount that the process runs from.
#[cfg(feature = "desktop")]
fn entry(app: &tauri::AppHandle) -> Option<auto_launch::AutoLaunch> {
    #[cfg(target_os = "linux")]
    let image = tauri::Manager::env(app).appimage;
    #[cfg(windows)]
    let image: Option<std::ffi::OsString> = None;
    let path = match image {
        Some(image) => image.into(),
        None => std::env::current_exe().ok()?,
    };
    auto_launch::AutoLaunchBuilder::new()
        .set_app_name(&app.package_info().name)
        .set_app_path(path.to_str()?)
        // An elevated run must not register the app for every user of the PC.
        .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser)
        .build()
        .ok()
}

#[cfg(feature = "desktop")]
pub fn reconcile(
    app: &tauri::AppHandle,
    saved: Option<bool>,
) -> Result<Option<bool>, crate::ipc::types::Code> {
    use crate::ipc::types::Code;
    let Some(enabled) = detect(app).desired(saved) else {
        return Ok(None);
    };
    let login = entry(app).ok_or(Code::Native)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packaging_defaults_never_override_an_explicit_choice() {
        assert_eq!(Package::Installed.desired(Some(false)), Some(false));
        assert_eq!(Package::ManagedImage.desired(None), Some(true));
        assert_eq!(Package::StandaloneImage.desired(None), Some(false));
        assert_eq!(Package::StandaloneImage.desired(Some(true)), Some(true));
        assert_eq!(Package::Unsupported.desired(Some(true)), None);
    }
}
