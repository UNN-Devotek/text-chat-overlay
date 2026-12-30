use std::{fs, io, path::PathBuf};

use gtk::glib::user_config_dir;
use tauri::{
    AppHandle, Manager,
    utils::{config::BundleType, platform::bundle_type},
};

use crate::platform::linux::update::is_extracted_image;

/// An entry in the login folder of the desktop.
pub(super) struct Login {
    file: PathBuf,
    entry: String,
}

/// The file that the player starts.
pub fn program(app: &AppHandle) -> Option<PathBuf> {
    // Programs that an AppImage starts inherit the variable behind `appimage`.
    let image = match bundle_type() {
        Some(BundleType::AppImage) => app.env().appimage,
        _ => None,
    };
    image
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
}

pub(super) fn login(app: &AppHandle) -> Option<Login> {
    let program = program(app)?;
    let program = program.to_str()?;
    // Linux marks the path of a program that an update replaced.
    let program = program.strip_suffix(" (deleted)").unwrap_or(program);
    let folder = user_config_dir().join("autostart");
    let arguments = if is_extracted_image() {
        " --appimage-extract-and-run"
    } else {
        ""
    };
    Login::new(folder, &app.package_info().name, program, arguments)
}

impl Login {
    fn new(folder: PathBuf, name: &str, program: &str, arguments: &str) -> Option<Self> {
        if program.contains(char::is_control) {
            return None;
        }
        let program = quote(program);
        Some(Self {
            file: folder.join(format!("{name}.desktop")),
            entry: format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec={program}{arguments}\n\
                 StartupNotify=false\nTerminal=false\n"
            ),
        })
    }

    pub(super) fn enable(&self) -> io::Result<()> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&self.file, &self.entry)
    }

    pub(super) fn disable(&self) -> io::Result<()> {
        fs::remove_file(&self.file)
    }

    pub(super) fn is_enabled(&self) -> io::Result<bool> {
        self.file.try_exists()
    }
}

/// The desktop decodes the value twice, first as a string and then as a quoted argument.
fn quote(argument: &str) -> String {
    let mut quoted = String::from('"');
    for character in argument.chars() {
        match character {
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '`' | '$' => quoted.extend(['\\', '\\', character]),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::linux::tests::Folder;

    #[test]
    fn writes_and_removes_one_quoted_entry() {
        let folder = Folder::new("login");
        let login = |program| {
            Login::new(
                folder.0.join("autostart"),
                "Text Chat Overlay",
                program,
                " --option",
            )
        };
        assert!(login("/opt/a\nb").is_none());
        let login = login(r#"/opt/My App/50%\"$x`"#).unwrap();
        assert!(!login.is_enabled().unwrap());
        login.enable().unwrap();
        login.enable().unwrap();
        assert!(login.is_enabled().unwrap());
        let written =
            fs::read_to_string(folder.0.join("autostart/Text Chat Overlay.desktop")).unwrap();
        assert!(
            written.contains("\nExec=\"/opt/My App/50%%\\\\\\\\\\\\\"\\\\$x\\\\`\" --option\n"),
            "{written}"
        );
        login.disable().unwrap();
        assert!(!login.is_enabled().unwrap());
    }
}
