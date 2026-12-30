use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM},
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, FindWindowW, GetWindowThreadProcessId, PostMessageW, WM_ENDSESSION,
        },
    },
    core::{BOOL, HSTRING, PWSTR},
};

use crate::platform::builds::{CLOSE_LIMIT, is_same};

struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: this value owns the open process handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Quits a running overlay of another build, so that this one takes its place. The same build
/// stays, and the single-instance plugin hands it this launch.
pub fn replace_other_build(identifier: &str) {
    let class = HSTRING::from(format!("{identifier}-sic"));
    let title = HSTRING::from(format!("{identifier}-siw"));
    // SAFETY: both strings live until the call returns.
    let Ok(window) = (unsafe { FindWindowW(&class, &title) }) else {
        return;
    };
    let mut pid = 0;
    // SAFETY: `pid` is writable.
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    // SAFETY: the call takes no pointers and returns a handle that `Process` closes.
    let Ok(process) = (unsafe { OpenProcess(access, false, pid) }).map(Process) else {
        return;
    };
    let is_other = std::env::current_exe()
        .ok()
        .zip(program(&process))
        .is_some_and(|(own, running)| matches!(is_same(&own, &running), Ok(false)));
    if is_other {
        // SAFETY: the callback only reads the process ID in its argument.
        let _ = unsafe { EnumWindows(Some(end_session), LPARAM(pid as isize)) };
        // SAFETY: the process handle is open.
        unsafe { WaitForSingleObject(process.0, CLOSE_LIMIT.as_millis() as u32) };
    }
}

fn program(process: &Process) -> Option<PathBuf> {
    let mut path = [0; 32_768];
    let mut length = path.len() as u32;
    let buffer = PWSTR(path.as_mut_ptr());
    // SAFETY: `buffer` holds `length` units, and the process handle is open.
    unsafe {
        QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buffer, &mut length).ok()?;
    }
    Some(OsString::from_wide(&path[..length as usize]).into())
}

/// The tray intercepts `WM_CLOSE`. The end of a session saves the settings and exits.
unsafe extern "system" fn end_session(window: HWND, wanted: LPARAM) -> BOOL {
    let mut pid = 0;
    // SAFETY: `pid` is writable, and a window that is gone only makes the calls fail.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid as isize == wanted.0 {
            let _ = PostMessageW(Some(window), WM_ENDSESSION, WPARAM(1), LPARAM(1));
        }
    }
    true.into()
}
