use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::platform::{DetectionError, GameDetector, GameSample, InputGrab};

const GAME: &str = "Fallout76.exe";
const MAX_ENTRIES: usize = 32_768;
const MAX_PASS: Duration = Duration::from_millis(250);
const MAX_COMMAND_LINE: u64 = 8_192;
const MAX_PASS_BYTES: u64 = 8 * 1024 * 1024;
const ESRCH: i32 = 3;

pub struct ProcfsDetector {
    root: PathBuf,
    max_bytes: u64,
}

impl ProcfsDetector {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            max_bytes: MAX_PASS_BYTES,
        }
    }
}

impl GameDetector for ProcfsDetector {
    fn sample(&mut self) -> Result<GameSample, DetectionError> {
        let started = Instant::now();
        let unavailable = |_| DetectionError::Unavailable;
        let user = fs::metadata(self.root.join("self"))
            .map_err(unavailable)?
            .uid();
        let entries = fs::read_dir(&self.root).map_err(unavailable)?;

        let mut games = Vec::new();
        let mut launchers = Vec::new();
        let mut input_grab = None;
        let mut budget = self.max_bytes;
        let mut complete = true;
        for (index, entry) in entries.enumerate() {
            if index >= MAX_ENTRIES || budget == 0 || started.elapsed() >= MAX_PASS {
                complete = false;
                break;
            }
            let Ok(entry) = entry else {
                complete = false;
                break;
            };
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse().ok())
            else {
                continue;
            };
            let limit = MAX_COMMAND_LINE.min(budget);
            let command_line = match read_command_line(&entry.path(), user, limit) {
                Ok(bytes) => bytes,
                Err(error) => {
                    complete &= has_vanished(&error);
                    continue;
                }
            };
            let length = command_line.len() as u64;
            budget -= length;
            complete &= length < limit || limit == MAX_COMMAND_LINE;
            let arguments = complete_arguments(&command_line, limit);
            input_grab = stronger(input_grab, classify_input_grab(&arguments));
            match arguments
                .iter()
                .position(|argument| is_named(argument, GAME))
            {
                Some(0) => games.push(pid),
                Some(_) => launchers.push(pid),
                None => {}
            }
        }

        games.append(&mut launchers);
        if games.is_empty() {
            return if complete {
                Ok(GameSample::default())
            } else {
                Err(DetectionError::Incomplete)
            };
        }
        Ok(GameSample {
            pids: games,
            input_grab,
        })
    }
}

/// Empty for a process of another user.
fn read_command_line(process: &Path, user: u32, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if fs::metadata(process)?.uid() == user {
        File::open(process.join("cmdline"))?
            .take(limit)
            .read_to_end(&mut bytes)?;
    }
    Ok(bytes)
}

fn has_vanished(error: &io::Error) -> bool {
    error.kind() == ErrorKind::NotFound || error.raw_os_error() == Some(ESRCH)
}

/// Drops an argument that the read limit cut off.
fn complete_arguments(command_line: &[u8], limit: u64) -> Vec<&[u8]> {
    let cut = command_line.len() as u64 == limit && !command_line.ends_with(&[0]);
    let mut arguments: Vec<_> = command_line.split(|byte| *byte == 0).collect();
    if cut || command_line.ends_with(&[0]) {
        arguments.pop();
    }
    arguments
}

fn is_named(argument: &[u8], name: &str) -> bool {
    argument
        .rsplit(|byte| matches!(byte, b'/' | b'\\'))
        .next()
        .is_some_and(|base| base.eq_ignore_ascii_case(name.as_bytes()))
}

fn classify_input_grab(arguments: &[&[u8]]) -> Option<InputGrab> {
    let start = arguments
        .iter()
        .position(|argument| is_named(argument, "gamescope"))?;
    let options = arguments[start + 1..]
        .iter()
        .take_while(|argument| **argument != b"--");
    options.fold(None, |grab, option| {
        let found = match *option {
            b"--force-grab-cursor" => Some(InputGrab::ForceGrabCursor),
            b"-f" | b"--fullscreen" => Some(InputGrab::Fullscreen),
            _ => None,
        };
        stronger(grab, found)
    })
}

fn stronger(first: Option<InputGrab>, second: Option<InputGrab>) -> Option<InputGrab> {
    match (first, second) {
        (Some(InputGrab::ForceGrabCursor), _) => first,
        (_, None) => first,
        _ => second,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Procfs(PathBuf);

    impl Procfs {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("tco-procfs-{}-{name}", std::process::id()));
            fs::create_dir_all(root.join("self")).unwrap();
            Self(root)
        }

        fn process(&self, pid: u32, arguments: &[&str]) {
            let folder = self.0.join(pid.to_string());
            fs::create_dir_all(&folder).unwrap();
            let line: String = arguments.iter().map(|text| format!("{text}\0")).collect();
            fs::write(folder.join("cmdline"), line).unwrap();
        }

        fn sample(&self) -> Result<GameSample, DetectionError> {
            ProcfsDetector::new(&self.0).sample()
        }
    }

    impl Drop for Procfs {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn matches_a_complete_argument_by_basename() {
        let procfs = Procfs::new("basename");
        procfs.process(10, &["editor", "/games/Fallout76.exe.txt"]);
        procfs.process(11, &["editor", "Fallout76Custom.ini", "NotFallout76.exe"]);
        assert_eq!(procfs.sample(), Ok(GameSample::default()));

        procfs.process(12, &["proton", "waitforexitandrun", "/games/Fallout76.exe"]);
        procfs.process(40, &[r"Z:\games\FALLOUT76.EXE", "-windowed"]);
        assert_eq!(procfs.sample().unwrap().pids, [40, 12]);
    }

    #[test]
    fn a_miss_is_unknown_when_a_process_could_not_be_read() {
        let procfs = Procfs::new("unreadable");
        fs::create_dir_all(procfs.0.join("20/cmdline")).unwrap();
        fs::create_dir_all(procfs.0.join("21")).unwrap();
        assert_eq!(procfs.sample(), Err(DetectionError::Incomplete));

        procfs.process(22, &["Fallout76.exe"]);
        assert_eq!(procfs.sample().unwrap().pids, [22]);
        assert_eq!(
            ProcfsDetector::new(procfs.0.join("missing")).sample(),
            Err(DetectionError::Unavailable)
        );
    }

    #[test]
    fn a_vanished_process_does_not_hide_a_miss() {
        let procfs = Procfs::new("vanished");
        fs::create_dir_all(procfs.0.join("30")).unwrap();
        assert_eq!(procfs.sample(), Ok(GameSample::default()));
    }

    #[test]
    fn ignores_an_argument_that_the_read_limit_cut_off() {
        let procfs = Procfs::new("limit");
        let padding = "x".repeat(MAX_COMMAND_LINE as usize - 1 - GAME.len());
        procfs.process(50, &[&padding, "Fallout76.exeXYZ"]);
        assert_eq!(procfs.sample(), Ok(GameSample::default()));
    }

    #[test]
    fn a_command_line_that_the_pass_limit_cut_off_is_unknown() {
        let procfs = Procfs::new("pass-limit");
        procfs.process(51, &["editor", "Fallout76.exeXYZ"]);
        let mut detector = ProcfsDetector::new(&procfs.0);
        detector.max_bytes = "editor\0Fallout76.exe".len() as u64;
        assert_eq!(detector.sample(), Err(DetectionError::Incomplete));
    }

    #[test]
    fn reports_the_strongest_gamescope_grab_only_for_its_own_options() {
        let procfs = Procfs::new("grab");
        procfs.process(
            60,
            &["gamescope", "-W", "1920", "--", "Fallout76.exe", "-f"],
        );
        assert_eq!(procfs.sample().unwrap().input_grab, None);

        procfs.process(61, &["/usr/bin/gamescope", "-f", "--", "steam"]);
        assert_eq!(
            procfs.sample().unwrap().input_grab,
            Some(InputGrab::Fullscreen)
        );

        procfs.process(62, &["gamescope", "--force-grab-cursor", "-f"]);
        assert_eq!(
            procfs.sample().unwrap().input_grab,
            Some(InputGrab::ForceGrabCursor)
        );
    }
}
