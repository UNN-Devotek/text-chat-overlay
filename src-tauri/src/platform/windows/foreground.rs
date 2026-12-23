use std::time::{Duration, Instant};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{
            EnumWindows, GA_ROOT, GW_OWNER, GetAncestor, GetForegroundWindow, GetWindow,
            GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE, SetForegroundWindow,
            ShowWindowAsync,
        },
    },
    core::BOOL,
};

use super::process;
use crate::platform::{ForegroundSampler, Owner, WindowError};

const REFRESH: Duration = Duration::from_secs(1);

struct Identified {
    window: isize,
    pid: u32,
    owner: Owner,
    at: Instant,
}

/// Sample every 100 ms.
#[derive(Default)]
pub struct WindowsForeground {
    identified: Option<Identified>,
}

impl ForegroundSampler for WindowsForeground {
    fn sample(&mut self) -> Result<Owner, WindowError> {
        let (window, pid) = foreground();
        if pid == 0 {
            return Ok(Owner::Unidentified);
        }
        if pid == std::process::id() {
            return Ok(Owner::Overlay);
        }
        let window = window.0 as isize;
        if let Some(known) = &self.identified
            && (known.window, known.pid) == (window, pid)
            && known.at.elapsed() < REFRESH
        {
            return Ok(known.owner);
        }
        self.identified = None;
        let owner = match process::runs_game(pid).map_err(|_| WindowError::Denied)? {
            Some(true) => Owner::Game,
            Some(false) => Owner::Other,
            None => return Ok(Owner::Unidentified),
        };
        self.identified = Some(Identified {
            window,
            pid,
            owner,
            at: Instant::now(),
        });
        Ok(owner)
    }
}

pub(super) fn is_foreground(window: HWND) -> bool {
    foreground().0 == window
}

/// Requires that the overlay owns the foreground, so that a late request never takes focus from
/// another application.
pub(super) fn activate_game() -> Result<(), WindowError> {
    let pids = process::game_pids().map_err(|_| WindowError::Denied)?;
    let game = main_window(&pids).ok_or(WindowError::NotFound)?;
    let (_, active) = foreground();
    if pids.contains(&active) {
        return Ok(());
    }
    if active != std::process::id() {
        return Err(WindowError::Denied);
    }
    // SAFETY: Both calls accept any window handle, and the asynchronous form cannot block on the game.
    unsafe {
        if IsIconic(game).as_bool() {
            let _ = ShowWindowAsync(game, SW_RESTORE);
        }
    }
    // SAFETY: The call accepts any window handle and reports a refusal.
    if unsafe { SetForegroundWindow(game) }.as_bool() {
        Ok(())
    } else {
        Err(WindowError::Denied)
    }
}

/// The process ID is 0 while no window has the foreground.
fn foreground() -> (HWND, u32) {
    // SAFETY: The calls accept a null or stale handle and then return null.
    let window = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) };
    (window, owner_pid(window))
}

fn owner_pid(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: `pid` is writable for the call, which accepts a stale handle.
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

struct Search<'a> {
    pids: &'a [u32],
    found: Option<HWND>,
}

fn main_window(pids: &[u32]) -> Option<HWND> {
    let mut search = Search { pids, found: None };
    // SAFETY: `search` outlives the synchronous enumeration that receives its address.
    // The result is unused because stopping at a match also returns an error.
    let _ = unsafe { EnumWindows(Some(match_window), LPARAM(&raw mut search as isize)) };
    search.found
}

unsafe extern "system" fn match_window(window: HWND, search: LPARAM) -> BOOL {
    // SAFETY: `main_window` passes a live and exclusively borrowed `Search`.
    let search = unsafe { &mut *(search.0 as *mut Search) };
    // SAFETY: Both calls accept a stale window handle.
    let main = unsafe { IsWindowVisible(window).as_bool() && GetWindow(window, GW_OWNER).is_err() };
    if main && search.pids.contains(&owner_pid(window)) {
        search.found = Some(window);
    }
    search.found.is_none().into()
}
