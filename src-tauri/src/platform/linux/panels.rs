use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gtk::glib::prelude::*;
use serde::{Deserialize, Serialize};

use super::bus::{Bus, Object};
use super::reconciler::{RETRY_DELAYS, Reconciler, Step};
use crate::platform::WindowError;

const SERVICE: &str = "org.kde.plasmashell";
const TIME_LIMIT: Duration = Duration::from_secs(6);
const MAX_RECORD: u64 = 64 * 1024;
const READ_MODES: &str = "const modes = []
for (const id of panelIds) {
  const panel = panelById(id)
  if (panel && !panel.locked) modes.push(id + '=' + panel.hiding)
}
print(modes.join(','))";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Hiding {
    None,
    AutoHide,
    DodgeWindows,
    WindowsGoBelow,
}

/// Hiding modes by panel ID.
type Modes = BTreeMap<u32, Hiding>;

/// Hides the Plasma panels for a target of true and restores them for false. Set false at
/// startup, before the game detection, to restore panels after a crash. `report` runs on the
/// worker thread.
pub fn spawn_panels(
    record: PathBuf,
    report: impl Fn(Result<(), WindowError>) + Send + 'static,
) -> Reconciler<bool> {
    let panels = Panels {
        bus: Bus::session(),
        record,
    };
    Reconciler::spawn(RETRY_DELAYS, move |step| {
        let result = match step {
            Step::Apply { target: true, .. } => panels.hide(),
            Step::Apply { target: false, .. } | Step::CleanUp => panels.restore(),
        };
        report(result);
        result.is_ok()
    })
}

struct Panels {
    bus: Bus,
    /// Exists exactly while original modes wait for their restoration.
    record: PathBuf,
}

impl Panels {
    fn hide(&self) -> Result<(), WindowError> {
        let originals = match self.read_record()? {
            Some(originals) => originals,
            None => {
                let mut modes = parse_modes(&self.evaluate(READ_MODES)?);
                modes.retain(|_, mode| *mode != Hiding::AutoHide);
                if modes.is_empty() {
                    return Ok(());
                }
                self.write_record(&modes)?;
                modes
            }
        };
        let hidden = originals.keys().map(|id| (*id, Hiding::AutoHide)).collect();
        self.apply(&hidden)
    }

    fn restore(&self) -> Result<(), WindowError> {
        let Some(originals) = self.read_record()? else {
            return Ok(());
        };
        self.apply(&originals)?;
        fs::remove_file(&self.record).map_err(|_| WindowError::Denied)
    }

    /// Succeeds only if each panel that still exists reports its new mode.
    fn apply(&self, modes: &Modes) -> Result<(), WindowError> {
        let json = serde_json::to_string(modes).map_err(|_| WindowError::Denied)?;
        let output = self.evaluate(&format!(
            "const modes = {json}
const failed = []
for (const id in modes) {{
  const panel = panelById(Number(id))
  if (!panel) continue
  if (!panel.locked) panel.hiding = modes[id]
  if (panel.hiding !== modes[id]) failed.push(id)
}}
print('failed=' + failed.join(','))"
        ))?;
        if output.trim() == "failed=" {
            Ok(())
        } else {
            Err(WindowError::Denied)
        }
    }

    fn evaluate(&self, script: &str) -> Result<String, WindowError> {
        let deadline = Instant::now() + TIME_LIMIT;
        let owner = self.bus.owner(SERVICE, deadline)?;
        let object = Object {
            owner: &owner,
            path: "/PlasmaShell",
            interface: "org.kde.PlasmaShell",
        };
        let arguments = Some((script,).to_variant());
        let (output,) = self
            .bus
            .call(object, "evaluateScript", arguments, deadline)?;
        Ok(output)
    }

    fn read_record(&self) -> Result<Option<Modes>, WindowError> {
        let file = match File::open(&self.record) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            file => file.map_err(|_| WindowError::Denied)?,
        };
        serde_json::from_reader(file.take(MAX_RECORD))
            .map(Some)
            .map_err(|_| WindowError::Denied)
    }

    fn write_record(&self, modes: &Modes) -> Result<(), WindowError> {
        let temporary = self.record.with_extension("json.tmp");
        let write = || {
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&temporary)?;
            file.write_all(&serde_json::to_vec(modes)?)?;
            file.sync_all()?;
            fs::rename(&temporary, &self.record)
        };
        write().map_err(|_| WindowError::Denied)
    }
}

/// Skips a panel with an unknown mode, because it could not be restored.
fn parse_modes(output: &str) -> Modes {
    output
        .trim()
        .split(',')
        .filter_map(|pair| {
            let (id, mode) = pair.split_once('=')?;
            let mode = serde_json::from_value(mode.into()).ok()?;
            Some((id.parse().ok()?, mode))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::super::bus::tests::PrivateBus;
    use super::super::tests::Folder;
    use super::*;

    const INTERFACES: &str = r#"<node><interface name="org.kde.PlasmaShell">
      <method name="evaluateScript"><arg type="s" direction="in"/><arg type="s" direction="out"/></method>
    </interface></node>"#;

    #[derive(Default)]
    struct Shell {
        modes: String,
        locked: bool,
        failed: &'static str,
        applied: Vec<String>,
    }

    fn start(name: &str, modes: &str) -> (Folder, PrivateBus, Arc<Mutex<Shell>>, Panels) {
        let folder = Folder::new(name);
        let shell = Arc::new(Mutex::new(Shell {
            modes: modes.into(),
            ..Shell::default()
        }));
        let shared = shell.clone();
        let mut bus = PrivateBus::new();
        bus.serve(
            SERVICE,
            INTERFACES,
            &["/PlasmaShell"],
            Box::new(move |_, _, _, arguments| {
                let mut shell = shared.lock().unwrap();
                let (script,) = arguments.get::<(String,)>().unwrap();
                if shell.locked {
                    return Err("Widgets are locked".into());
                }
                let output = if script == READ_MODES {
                    shell.modes.clone()
                } else {
                    let first = script.lines().next().unwrap();
                    shell.applied.push(first.replace("const modes = ", ""));
                    format!("failed={}", shell.failed)
                };
                Ok(Some((output,).to_variant()))
            }),
        );
        let panels = Panels {
            bus: bus.client(),
            record: folder.0.join("panel-recovery.json"),
        };
        (folder, bus, shell, panels)
    }

    #[test]
    fn records_the_original_modes_and_restores_them_after_a_crash() {
        let modes = "424=none,7=autohide,9=windowsgobelow,11=future";
        let (_folder, bus, shell, panels) = start("panels", modes);
        assert_eq!(panels.hide(), Ok(()));
        shell.lock().unwrap().modes = "424=autohide,7=autohide,9=autohide".into();

        let restarted = Panels {
            bus: bus.client(),
            record: panels.record.clone(),
        };
        assert_eq!(restarted.hide(), Ok(()));
        assert_eq!(restarted.restore(), Ok(()));
        assert_eq!(
            shell.lock().unwrap().applied,
            [
                r#"{"9":"autohide","424":"autohide"}"#,
                r#"{"9":"autohide","424":"autohide"}"#,
                r#"{"9":"windowsgobelow","424":"none"}"#,
            ]
        );
        assert!(!panels.record.exists());
        assert_eq!(restarted.restore(), Ok(()));
        assert_eq!(shell.lock().unwrap().applied.len(), 3);
    }

    #[test]
    fn keeps_the_record_until_the_restoration_succeeds() {
        let (_folder, _bus, shell, panels) = start("panels-failed", "1=none");
        shell.lock().unwrap().locked = true;
        assert_eq!(panels.hide(), Err(WindowError::Denied));
        assert!(!panels.record.exists());

        shell.lock().unwrap().locked = false;
        assert_eq!(panels.hide(), Ok(()));
        shell.lock().unwrap().failed = "1";
        assert_eq!(panels.restore(), Err(WindowError::Denied));
        assert!(panels.record.exists());
        shell.lock().unwrap().failed = "";
        assert_eq!(panels.restore(), Ok(()));
        assert!(!panels.record.exists());
    }

    #[test]
    fn a_damaged_record_never_reaches_the_shell() {
        let (_folder, _bus, shell, panels) = start("panels-damaged", "1=none");
        fs::write(&panels.record, r#"{"1":"none'];print(1)"}"#).unwrap();
        assert_eq!(panels.restore(), Err(WindowError::Denied));
        assert!(shell.lock().unwrap().applied.is_empty());
    }
}
