use std::ffi::OsString;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const MAX_OUTPUT: u64 = 8 * 1024 * 1024;
const SIGKILL: i32 = 9;

#[derive(Debug, PartialEq, Eq)]
pub enum CommandError {
    NotStarted,
    TimedOut,
    Signal(i32),
    Exit(i32),
}

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

pub fn find_program(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(name))
        .find(|path| {
            path.metadata()
                .is_ok_and(|data| data.is_file() && data.permissions().mode() & 0o111 != 0)
        })
}

/// Returns the standard output. The time limit also covers descendants that keep it open.
pub fn run(command: Command, limit: Duration) -> Result<Vec<u8>, CommandError> {
    execute(command, Stdio::piped(), limit)
}

pub fn run_silently(command: Command, limit: Duration) -> Result<(), CommandError> {
    execute(command, Stdio::null(), limit).map(|_| ())
}

/// Kills the whole process group at the time limit.
fn execute(mut command: Command, stdout: Stdio, limit: Duration) -> Result<Vec<u8>, CommandError> {
    let deadline = Instant::now() + limit;
    leave_bundle(&mut command);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|_| CommandError::NotStarted)?;
    let output = read_output(&mut child, deadline);
    let status = output
        .is_some()
        .then(|| wait(&mut child, deadline))
        .flatten();
    let (Some(output), Some(status)) = (output, status) else {
        kill_group(&mut child);
        return Err(CommandError::TimedOut);
    };
    match (status.signal(), status.code()) {
        (Some(signal), _) => Err(CommandError::Signal(signal)),
        (None, Some(0)) => Ok(output),
        (None, code) => Err(CommandError::Exit(code.unwrap_or(-1))),
    }
}

fn read_output(child: &mut Child, deadline: Instant) -> Option<Vec<u8>> {
    let Some(stdout) = child.stdout.take() else {
        return Some(Vec::new());
    };
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if stdout.take(MAX_OUTPUT).read_to_end(&mut bytes).is_ok() {
            let _ = sender.send(bytes);
        }
    });
    receiver
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .ok()
}

fn wait(child: &mut Child, deadline: Instant) -> Option<std::process::ExitStatus> {
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(2));
    }
}

fn kill_group(child: &mut Child) {
    // SAFETY: the child leads its own process group and is not reaped yet, so the ID is valid.
    unsafe { kill(-(child.id() as i32), SIGKILL) };
    let _ = child.wait();
}

/// An AppImage points library and interpreter paths at its own mount, which breaks host programs.
fn leave_bundle(command: &mut Command) {
    let Some(bundle) = std::env::var_os("APPDIR").map(PathBuf::from) else {
        return;
    };
    for (name, value) in std::env::vars_os() {
        if name == "APPDIR" {
            continue;
        }
        match without_bundle(&value, &bundle) {
            Some(kept) if kept.is_empty() => command.env_remove(name),
            Some(kept) => command.env(name, kept),
            None => continue,
        };
    }
}

fn without_bundle(value: &OsString, bundle: &Path) -> Option<OsString> {
    let paths: Vec<_> = std::env::split_paths(value).collect();
    let kept: Vec<_> = paths
        .iter()
        .filter(|path| !path.starts_with(bundle))
        .collect();
    (kept.len() < paths.len())
        .then(|| std::env::join_paths(kept).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn distinguishes_success_exit_codes_and_signals() {
        let limit = Duration::from_secs(5);
        assert_eq!(run(shell("echo ok"), limit), Ok(b"ok\n".to_vec()));
        assert_eq!(run(shell("exit 3"), limit), Err(CommandError::Exit(3)));
        assert_eq!(
            run(shell("kill -6 $$"), limit),
            Err(CommandError::Signal(6))
        );
        assert_eq!(
            run(Command::new("/nonexistent"), limit),
            Err(CommandError::NotStarted)
        );
    }

    #[test]
    fn the_time_limit_also_ends_grandchildren() {
        let started = Instant::now();
        let result = run(shell("sleep 30 & sleep 30"), Duration::from_millis(100));
        assert_eq!(result, Err(CommandError::TimedOut));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn removes_only_bundle_paths() {
        let clean = |value: &str| without_bundle(&value.into(), Path::new("/tmp/.mount_a"));
        assert_eq!(
            clean("/tmp/.mount_a/usr/lib:/opt/lib"),
            Some("/opt/lib".into())
        );
        assert_eq!(clean("/tmp/.mount_a/usr"), Some("".into()));
        assert_eq!(clean("/usr/lib:/opt/lib"), None);
    }
}
