use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use gtk::glib::prelude::*;

use super::bus::{Bus, Object};
use super::command;
use crate::platform::builds::{CLOSE_LIMIT, is_same};

const BUS_LIMIT: Duration = Duration::from_secs(2);
const INTERVAL: Duration = Duration::from_millis(2500);

/// Quits a running overlay of another build, so that this one takes its place. The same build
/// stays, and the single-instance plugin hands it this launch.
pub fn replace_other_build(identifier: &str) {
    let Some(pid) = running_instance(identifier) else {
        return;
    };
    let running = PathBuf::from(format!("/proc/{pid}/exe"));
    let is_other = matches!(is_same(Path::new("/proc/self/exe"), &running), Ok(false));
    if !is_other || !command::terminate(pid) {
        return;
    }
    let deadline = Instant::now() + CLOSE_LIMIT;
    while running.read_link().is_ok() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
}

/// The process that holds the name of the single-instance plugin.
fn running_instance(identifier: &str) -> Option<u32> {
    let daemon = Object {
        owner: "org.freedesktop.DBus",
        path: "/org/freedesktop/DBus",
        interface: "org.freedesktop.DBus",
    };
    let name = (format!("{identifier}.SingleInstance"),).to_variant();
    let deadline = Instant::now() + BUS_LIMIT;
    let reply: Result<(u32,), _> =
        Bus::session().call(daemon, "GetConnectionUnixProcessID", Some(name), deadline);
    reply.ok().map(|(pid,)| pid)
}

/// Starts the program again when an update replaces its file. The new process then replaces this
/// one.
pub fn watch_program(path: PathBuf) {
    let mut program = Program::new(path);
    thread::spawn(move || {
        loop {
            thread::sleep(INTERVAL);
            if program.is_replaced() {
                log::info!("program replaced");
                if command::start(program.launch()).is_err() {
                    log::warn!("new program not started");
                }
            }
        }
    });
}

/// Inode, size and time of the last change.
type Identity = (u64, u64, i64, i64);

struct Program {
    path: PathBuf,
    known: Option<Identity>,
    candidate: Option<Identity>,
}

impl Program {
    fn new(path: PathBuf) -> Self {
        Self {
            known: identity(&path),
            path,
            candidate: None,
        }
    }

    /// True once for each new file that is executable and did not change since the last call,
    /// because a copy can still be in progress.
    fn is_replaced(&mut self) -> bool {
        let found = identity(&self.path).filter(|found| Some(*found) != self.known);
        let is_complete = found.is_some() && found == self.candidate;
        self.candidate = found;
        if is_complete {
            self.known = found;
        }
        is_complete
    }

    fn launch(&self) -> Command {
        let mut command = Command::new(&self.path);
        if is_extracted_image() {
            command.env("APPIMAGE_EXTRACT_AND_RUN", "1");
        }
        command
    }
}

/// Whether this AppImage runs without FUSE.
pub fn is_extracted_image() -> bool {
    std::env::var("APPDIR").is_ok_and(|folder| folder.contains("appimage_extracted_"))
}

fn identity(path: &Path) -> Option<Identity> {
    let data = path.metadata().ok()?;
    (data.is_file() && data.mode() & 0o111 != 0)
        .then(|| (data.ino(), data.size(), data.mtime(), data.mtime_nsec()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::tests::Folder;
    use super::*;

    #[test]
    fn a_replaced_program_starts_once_and_only_when_it_is_complete() {
        let folder = Folder::new("update");
        let path = folder.script("overlay", "old");
        let mut program = Program::new(path.clone());
        assert!(!program.is_replaced());

        fs::remove_file(&path).unwrap();
        assert!(!program.is_replaced());
        fs::write(&path, "not executable yet").unwrap();
        assert!(!program.is_replaced());
        assert!(!program.is_replaced());

        folder.script("overlay", "new");
        assert!(!program.is_replaced());
        folder.script("overlay", "new and longer");
        assert!(!program.is_replaced());
        assert!(program.is_replaced());
        assert!(!program.is_replaced());
    }
}
