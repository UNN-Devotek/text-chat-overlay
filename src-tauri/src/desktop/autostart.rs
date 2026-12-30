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

/// The player can also turn the entry off in the system. Only a `request` in the overlay turns it on again.
#[cfg(feature = "desktop")]
pub fn reconcile(
    app: &tauri::AppHandle,
    saved: Option<bool>,
    request: bool,
) -> Result<Option<bool>, crate::ipc::types::Code> {
    use crate::ipc::types::Code;
    let Some(enabled) = detect(app).desired(saved) else {
        return Ok(None);
    };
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
