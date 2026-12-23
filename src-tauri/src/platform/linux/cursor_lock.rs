use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::command::{CommandError, find_program, run_silently};
use crate::platform::GameDetector;

const REGISTRY: &str = "steamapps/compatdata/1151340/pfx/user.reg";
const SECTION: &str = r"[software\\wine\\x11 driver]";
const MAX_REGISTRY: u64 = 64 * 1024 * 1024;
const FLATPAK_APP: &str = "com.github.Matoking.protontricks";
const DETECT_LIMIT: Duration = Duration::from_secs(5);
const STEP_LIMIT: Duration = Duration::from_secs(120);
const GRAB_FULLSCREEN: [&str; 2] = ["1151340", "grabfullscreen=y"];
const GRAB_POINTER: [&str; 3] = [
    "-c",
    r#"wine reg add "HKCU\Software\Wine\X11 Driver" /v GrabPointer /t REG_SZ /d Y /f && wineserver -w"#,
    "1151340",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CursorLock {
    pub fullscreen: bool,
    pub pointer: bool,
}

impl CursorLock {
    pub fn is_complete(self) -> bool {
        self.fullscreen && self.pointer
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairOutcome {
    Applied,
    GameRunning,
    NoProtontricks,
    NoPrefix,
    /// The prefix can hold the first of the two values.
    Partial,
    Failed,
}

/// None without a readable prefix in any Steam library.
pub fn inspect(libraries: &[PathBuf]) -> Option<CursorLock> {
    libraries.iter().find_map(|library| {
        let file = File::open(library.join(REGISTRY)).ok()?;
        read_registry(BufReader::new(file.take(MAX_REGISTRY)))
    })
}

fn read_registry(mut registry: impl BufRead) -> Option<CursorLock> {
    let mut lock = CursorLock::default();
    let mut in_section = false;
    let mut bytes = Vec::new();
    while registry.read_until(b'\n', &mut bytes).ok()? > 0 {
        let line = String::from_utf8_lossy(&bytes).trim().to_ascii_lowercase();
        bytes.clear();
        if line.starts_with('[') {
            if in_section {
                break;
            }
            in_section = line.starts_with(SECTION);
        } else if in_section {
            let enabled = line.ends_with(r#"="y""#);
            if line.starts_with(r#""grabfullscreen"="#) {
                lock.fullscreen = enabled;
            } else if line.starts_with(r#""grabpointer"="#) {
                lock.pointer = enabled;
            }
        }
    }
    Some(lock)
}

/// Blocks for up to four minutes. Call only after the user asked for the repair.
pub fn repair(libraries: &[PathBuf], detector: &mut dyn GameDetector) -> RepairOutcome {
    let Some(tool) = find_protontricks() else {
        return RepairOutcome::NoProtontricks;
    };
    repair_with(&tool, libraries, detector)
}

fn repair_with(
    tool: &[String],
    libraries: &[PathBuf],
    detector: &mut dyn GameDetector,
) -> RepairOutcome {
    if inspect(libraries).is_none() {
        return RepairOutcome::NoPrefix;
    }
    let mut run_step = |arguments: &[&str]| {
        match detector.sample() {
            Ok(sample) if sample.pids.is_empty() => {}
            Ok(_) => return Err(RepairOutcome::GameRunning),
            Err(_) => return Err(RepairOutcome::Failed),
        }
        let mut command = Command::new(&tool[0]);
        command.args(&tool[1..]).args(arguments);
        run_silently(command, STEP_LIMIT).map_err(|_: CommandError| RepairOutcome::Failed)
    };
    if let Err(outcome) = run_step(&GRAB_FULLSCREEN) {
        return outcome;
    }
    if run_step(&GRAB_POINTER).is_err() {
        return RepairOutcome::Partial;
    }
    match inspect(libraries) {
        Some(lock) if lock.is_complete() => RepairOutcome::Applied,
        _ => RepairOutcome::Partial,
    }
}

fn find_protontricks() -> Option<Vec<String>> {
    if let Some(path) = find_program("protontricks") {
        return Some(vec![path.to_str()?.to_owned()]);
    }
    let flatpak = find_program("flatpak")?;
    let mut command = Command::new(&flatpak);
    command.args(["info", FLATPAK_APP]);
    run_silently(command, DETECT_LIMIT).ok()?;
    let flatpak = flatpak.to_str()?;
    Some([flatpak, "run", FLATPAK_APP].map(str::to_owned).to_vec())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::tests::Folder;
    use super::*;
    use crate::platform::{DetectionError, GameSample};

    struct Scripted(Vec<Result<GameSample, DetectionError>>);

    impl GameDetector for Scripted {
        fn sample(&mut self) -> Result<GameSample, DetectionError> {
            self.0.remove(0)
        }
    }

    fn absent() -> Result<GameSample, DetectionError> {
        Ok(GameSample::default())
    }

    fn running() -> Result<GameSample, DetectionError> {
        Ok(GameSample {
            pids: vec![1],
            input_grab: None,
        })
    }

    fn prefix(folder: &Folder, registry: &str) -> PathBuf {
        let path = folder.0.join(REGISTRY);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, registry).unwrap();
        path
    }

    #[test]
    fn reads_only_the_global_driver_section() {
        let read = |text: &str| read_registry(text.as_bytes()).unwrap();
        let complete = "WINE REGISTRY Version 2\n\n[Software\\\\Wine\\\\X11 Driver] 1700000000\n#time=1\n\"GrabFullscreen\"=\"y\"\n\"GrabPointer\"=\"Y\"\n";
        assert!(read(complete).is_complete());
        let per_program = "[Software\\\\Wine\\\\AppDefaults\\\\a.exe\\\\X11 Driver] 1\n\"GrabPointer\"=\"Y\"\n[Software\\\\Wine\\\\X11 Driver] 1\n\"GrabFullscreen\"=\"N\"\n";
        assert_eq!(read(per_program), CursorLock::default());
    }

    #[test]
    fn repairs_only_a_stopped_game_and_verifies_the_registry() {
        let folder = Folder::new("cursor");
        let libraries = [folder.0.clone()];
        let log = folder.0.join("log");
        let step = format!("printf '%s|' \"$@\" >> {}", log.display());
        let ineffective = [folder.script("ineffective", &step).display().to_string()];
        let mut stopped = Scripted(vec![absent(), absent()]);
        assert_eq!(
            repair_with(&ineffective, &libraries, &mut stopped),
            RepairOutcome::NoPrefix
        );

        let registry = prefix(&folder, "");
        let cases = [
            (vec![running()], RepairOutcome::GameRunning),
            (vec![Err(DetectionError::Incomplete)], RepairOutcome::Failed),
        ];
        for (samples, expected) in cases {
            let outcome = repair_with(&ineffective, &libraries, &mut Scripted(samples));
            assert_eq!(outcome, expected);
        }
        assert!(!log.exists());
        let mut started_between = Scripted(vec![absent(), running()]);
        assert_eq!(
            repair_with(&ineffective, &libraries, &mut started_between),
            RepairOutcome::Partial
        );
        assert_eq!(
            fs::read_to_string(&log).unwrap(),
            "1151340|grabfullscreen=y|"
        );

        let write = format!(
            r#"printf '%s\n' '[Software\\Wine\\X11 Driver] 1' '"GrabFullscreen"="y"' '"GrabPointer"="Y"' > "{}""#,
            registry.display()
        );
        let working = [folder.script("working", &write).display().to_string()];
        assert_eq!(
            repair_with(&working, &libraries, &mut stopped),
            RepairOutcome::Applied
        );
    }
}
