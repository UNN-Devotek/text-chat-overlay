use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use serde::Deserialize;

use super::WM_CLASS;
use super::command::{CommandError, find_program, run, run_silently};
use crate::platform::{AppliedState, OutputStacking, WindowError};

const TIME_LIMIT: Duration = Duration::from_secs(2);

#[derive(Deserialize)]
struct Client {
    address: String,
    class: String,
    pid: i64,
    floating: bool,
    xwayland: bool,
    /// Missing in versions that do not report it. The dispatcher toggles, so it needs this state.
    pinned: Option<bool>,
}

/// The pin belongs to the window and ends with it.
pub struct HyprlandPin {
    program: PathBuf,
    pid: u32,
}

impl HyprlandPin {
    pub fn new() -> Option<Self> {
        Some(Self {
            program: find_program("hyprctl")?,
            pid: std::process::id(),
        })
    }

    fn overlay(&self) -> Result<Client, WindowError> {
        let mut command = Command::new(&self.program);
        command.args(["clients", "-j"]);
        let clients = run(command, TIME_LIMIT)?;
        find_overlay(&clients, self.pid)
    }

    /// Versions with a Lua configuration refuse the first form, and older ones the second.
    fn pin(&self, address: &str, wanted: bool) -> Result<(), WindowError> {
        let action = if wanted { "enable" } else { "disable" };
        let toggle = format!("pin address:{address}");
        let lua = format!(
            r#"hl.dsp.window.pin({{ action = "{action}", window = "address:{address}" }})"#
        );
        for dispatcher in [toggle, lua] {
            let mut command = Command::new(&self.program);
            command.args(["dispatch", &dispatcher]);
            match run_silently(command, TIME_LIMIT) {
                Ok(()) | Err(CommandError::Exit(_)) => {}
                Err(error) => return Err(error.into()),
            }
            let changed = self.overlay()?;
            if changed.address != address {
                break;
            }
            if changed.pinned == Some(wanted) {
                return Ok(());
            }
        }
        Err(WindowError::Denied)
    }
}

impl OutputStacking for HyprlandPin {
    fn reconcile(&self, wanted: bool) -> Result<AppliedState, WindowError> {
        let client = match self.overlay() {
            Err(WindowError::NotFound) if !wanted => return Ok(AppliedState::Ordinary),
            client => client?,
        };
        if client.pinned.ok_or(WindowError::Unsupported)? != wanted {
            if wanted && !(client.floating && client.xwayland) {
                return Err(WindowError::Denied);
            }
            self.pin(&client.address, wanted)?;
        }
        Ok(if wanted {
            AppliedState::Elevated
        } else {
            AppliedState::Ordinary
        })
    }
}

fn find_overlay(clients: &[u8], pid: u32) -> Result<Client, WindowError> {
    let clients: Vec<serde_json::Value> =
        serde_json::from_slice(clients).map_err(|_| WindowError::Unsupported)?;
    let mut matches = clients
        .into_iter()
        .filter_map(|client| serde_json::from_value::<Client>(client).ok())
        .filter(|client| client.pid == i64::from(pid) && client.class == WM_CLASS);
    let client = matches.next().ok_or(WindowError::NotFound)?;
    if matches.next().is_some() || !is_address(&client.address) {
        return Err(WindowError::Denied);
    }
    Ok(client)
}

fn is_address(address: &str) -> bool {
    address.strip_prefix("0x").is_some_and(|digits| {
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::Folder;
    use super::*;

    /// Changes the pin like the compositor, but only for the dispatcher that `accepted` begins.
    fn compositor(folder: &Folder, floating: bool, accepted: &str) -> HyprlandPin {
        let state = folder.0.join("pinned");
        std::fs::write(&state, "false").unwrap();
        let state = state.display();
        let toggle = format!(
            r#"case "$2" in '{accepted}'*) [ $(cat {state}) = true ] && echo false > {state} || echo true > {state} ;; esac"#
        );
        let log = folder.0.join("log");
        let body = format!(
            r#"if [ "$1" = dispatch ]; then echo "$*" >> {log}; {toggle}; exit 0; fi
echo '[{{"class":"other","pid":7}},{{"address":"0xa1","class":"text-chat-overlay","pid":7,"floating":{floating},"xwayland":true,"pinned":'$(cat {state})'}}]'"#,
            log = log.display()
        );
        HyprlandPin {
            program: folder.script("hyprctl", &body),
            pid: 7,
        }
    }

    #[test]
    fn pins_once_and_unpins() {
        let folder = Folder::new("hyprland");
        let pin = compositor(&folder, true, "pin ");
        assert_eq!(pin.reconcile(true), Ok(AppliedState::Elevated));
        assert_eq!(pin.reconcile(true), Ok(AppliedState::Elevated));
        assert_eq!(pin.reconcile(false), Ok(AppliedState::Ordinary));
        let log = std::fs::read_to_string(folder.0.join("log")).unwrap();
        assert_eq!(log, "dispatch pin address:0xa1\n".repeat(2));
    }

    #[test]
    fn pins_with_a_lua_configuration() {
        let folder = Folder::new("hyprland-lua");
        let pin = compositor(&folder, true, "hl.");
        assert_eq!(pin.reconcile(true), Ok(AppliedState::Elevated));
        assert_eq!(pin.reconcile(false), Ok(AppliedState::Ordinary));
        let log = std::fs::read_to_string(folder.0.join("log")).unwrap();
        let last = r#"dispatch hl.dsp.window.pin({ action = "disable", window = "address:0xa1" })"#;
        assert_eq!(log.lines().last(), Some(last));
    }

    #[test]
    fn reports_a_tiled_window_and_an_ineffective_dispatcher() {
        let folder = Folder::new("hyprland-denied");
        let tiled = compositor(&folder, false, "pin ");
        assert_eq!(tiled.reconcile(true), Err(WindowError::Denied));
        assert!(!folder.0.join("log").exists());
        let ineffective = compositor(&folder, true, "other");
        assert_eq!(ineffective.reconcile(true), Err(WindowError::Denied));
    }

    #[test]
    fn rejects_ambiguous_clients_and_addresses() {
        let client = |address: &str| {
            format!(
                r#"{{"address":"{address}","class":"{WM_CLASS}","pid":7,"floating":true,"xwayland":true}}"#
            )
        };
        let find = |json: String| find_overlay(json.as_bytes(), 7).err();
        let two = format!("[{},{}]", client("0x1"), client("0x2"));
        assert_eq!(find(two), Some(WindowError::Denied));
        let injected = format!("[{}]", client("0x1;x"));
        assert_eq!(find(injected), Some(WindowError::Denied));
        assert_eq!(find("[]".into()), Some(WindowError::NotFound));
    }
}
