use std::{
    ops::ControlFlow,
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::{CloseHandle, ERROR_NO_MORE_FILES, HANDLE},
    System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    },
};

use crate::platform::{DetectionError, GameDetector, GameSample};

const GAME_EXECUTABLES: [&str; 2] = ["Fallout76.exe", "Project76_GamePass.exe"];
const MAX_ENTRIES: usize = 32_768;
const MAX_DURATION: Duration = Duration::from_millis(250);

struct Snapshot(HANDLE);

impl Drop for Snapshot {
    fn drop(&mut self) {
        // SAFETY: This value owns the open snapshot handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[derive(Default)]
pub struct WindowsGameDetector;

impl GameDetector for WindowsGameDetector {
    fn sample(&mut self) -> Result<GameSample, DetectionError> {
        let mut sample = GameSample::default();
        scan(|pid, name| {
            if !is_game(name) {
                return ControlFlow::Continue(());
            }
            sample.pids.push(pid);
            ControlFlow::Break(())
        })?;
        Ok(sample)
    }
}

pub(super) fn game_pids() -> Result<Vec<u32>, DetectionError> {
    let mut pids = Vec::new();
    scan(|pid, name| {
        if is_game(name) {
            pids.push(pid);
        }
        ControlFlow::Continue(())
    })?;
    Ok(pids)
}

/// Returns `None` if the process has ended.
pub(super) fn runs_game(wanted: u32) -> Result<Option<bool>, DetectionError> {
    let mut result = None;
    scan(|pid, name| {
        if pid != wanted {
            return ControlFlow::Continue(());
        }
        result = Some(is_game(name));
        ControlFlow::Break(())
    })?;
    Ok(result)
}

fn scan(mut visit: impl FnMut(u32, &[u16]) -> ControlFlow<()>) -> Result<(), DetectionError> {
    let started = Instant::now();
    // SAFETY: The call takes no pointers and returns a handle that `Snapshot` closes.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
        .map(Snapshot)
        .map_err(|_| DetectionError::Unavailable)?;
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: The snapshot is open and `entry` is writable with its size set.
    unsafe { Process32FirstW(snapshot.0, &mut entry) }.map_err(|_| DetectionError::Incomplete)?;
    for _ in 0..MAX_ENTRIES {
        let name = entry.szExeFile.split(|unit| *unit == 0).next();
        if visit(entry.th32ProcessID, name.unwrap_or_default()).is_break() {
            return Ok(());
        }
        if started.elapsed() > MAX_DURATION {
            return Err(DetectionError::Incomplete);
        }
        // SAFETY: The snapshot is open and `entry` is writable with its size set.
        match unsafe { Process32NextW(snapshot.0, &mut entry) } {
            Ok(()) => {}
            Err(error) if error.code() == ERROR_NO_MORE_FILES.to_hresult() => return Ok(()),
            Err(_) => return Err(DetectionError::Incomplete),
        }
    }
    Err(DetectionError::Incomplete)
}

fn is_game(name: &[u16]) -> bool {
    GAME_EXECUTABLES.iter().any(|game| {
        name.len() == game.len()
            && name.iter().zip(game.bytes()).all(|(unit, expected)| {
                u8::try_from(*unit).is_ok_and(|byte| byte.eq_ignore_ascii_case(&expected))
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(name: &str) -> Vec<u16> {
        name.encode_utf16().collect()
    }

    #[test]
    fn matches_complete_game_names_only() {
        assert!(is_game(&wide("FALLOUT76.EXE")));
        assert!(is_game(&wide("project76_gamepass.exe")));
        assert!(!is_game(&wide("Fallout76.exe.bak")));
        assert!(!is_game(&wide("Fallout76Launcher.exe")));
        assert!(!is_game(&[]));
    }

    #[test]
    fn enumerates_the_live_process_list() {
        assert_eq!(runs_game(std::process::id()), Ok(Some(false)));
        // Process IDs are multiples of four.
        assert_eq!(runs_game(u32::MAX), Ok(None));
    }
}
