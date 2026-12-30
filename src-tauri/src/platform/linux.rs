#[cfg(feature = "desktop")]
pub mod backend;
#[cfg(feature = "desktop")]
mod bus;
#[cfg(feature = "desktop")]
pub mod command;
#[cfg(feature = "desktop")]
pub mod cursor_lock;
pub mod detector;
#[cfg(feature = "desktop")]
pub mod foreground;
#[cfg(feature = "desktop")]
mod hyprland;
#[cfg(feature = "desktop")]
mod kwin;
#[cfg(feature = "desktop")]
mod kwin_rule;
#[cfg(feature = "desktop")]
mod kwin_script;
#[cfg(feature = "desktop")]
pub mod panels;
#[cfg(feature = "desktop")]
pub mod reconciler;
#[cfg(feature = "desktop")]
pub mod session;
#[cfg(feature = "desktop")]
pub mod stacking;
#[cfg(feature = "desktop")]
pub mod update;
#[cfg(feature = "desktop")]
pub mod webview;
#[cfg(feature = "desktop")]
pub mod window;
#[cfg(feature = "desktop")]
mod x11;

/// Instance and class of the overlay window. The KWin script, the KWin rule and Hyprland match it.
#[cfg(feature = "desktop")]
pub const WM_CLASS: &str = "text-chat-overlay";

#[cfg(feature = "desktop")]
fn is_game_class(class: &str) -> bool {
    let class = class.to_ascii_lowercase();
    let name = class.strip_suffix(".exe").unwrap_or(&class);
    matches!(name, "fallout76" | "project76_gamepass") || class == "steam_app_1151340"
}

#[cfg(all(test, feature = "desktop"))]
pub(crate) mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("tco-{}-{name}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        pub fn script(&self, name: &str, body: &str) -> PathBuf {
            let text = self.0.join(format!("{name}.txt"));
            fs::write(&text, format!("#!/bin/sh\n{body}\n")).unwrap();
            // A test that forks meanwhile would inherit a writable handle and block the start.
            let path = self.0.join(name);
            let installed = Command::new("install")
                .args(["-m", "755"])
                .args([&text, &path])
                .status();
            assert!(installed.unwrap().success());
            path
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
