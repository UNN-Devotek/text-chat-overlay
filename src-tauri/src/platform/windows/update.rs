use std::{
    ffi::OsString,
    io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM},
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, FindWindowW, GetClassNameW, GetWindowThreadProcessId, PostMessageW,
            WM_ENDSESSION,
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
    let Some((pid, process)) = instance(identifier) else {
        return;
    };
    let is_other = std::env::current_exe()
        .ok()
        .zip(program(&process))
        .is_some_and(|(own, running)| matches!(is_same(&own, &running), Ok(false)));
    if is_other {
        close(pid, &process);
    }
}

fn instance(identifier: &str) -> Option<(u32, Process)> {
    let class = HSTRING::from(format!("{identifier}-sic"));
    let title = HSTRING::from(format!("{identifier}-siw"));
    // SAFETY: both strings live until the call returns.
    let window = unsafe { FindWindowW(&class, &title) }.ok()?;
    let mut pid = 0;
    // SAFETY: `pid` is writable.
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    // SAFETY: the call takes no pointers and returns a handle that `Process` closes.
    let process = unsafe { OpenProcess(access, false, pid) }
        .ok()
        .map(Process)?;
    Some((pid, process))
}

fn close(pid: u32, process: &Process) -> bool {
    // SAFETY: the callback only reads the process ID in its argument. The process handle is open.
    unsafe {
        let _ = EnumWindows(Some(end_session), LPARAM(pid as isize));
        WaitForSingleObject(process.0, CLOSE_LIMIT.as_millis() as u32) == WAIT_OBJECT_0
    }
}

fn legacy_identifier(folder: &Path, identifier: &str) -> io::Result<String> {
    let canonical = folder.canonicalize()?;
    let digest = Sha256::digest(canonical.as_os_str().as_encoded_bytes());
    let suffix: String = digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(format!("{identifier}.{suffix}"))
}

pub fn portable_source(
    folder: &Path,
    identifier: &str,
    beside: bool,
) -> io::Result<Option<PathBuf>> {
    let mut candidates = Vec::<String>::new();
    if beside {
        candidates.push(legacy_identifier(folder, identifier)?);
    } else {
        // SAFETY: EnumWindows is synchronous and the callback only writes to this vector.
        unsafe {
            EnumWindows(
                Some(legacy_windows),
                LPARAM(&mut candidates as *mut _ as isize),
            )
        }
        .map_err(io::Error::other)?;
    }
    candidates.sort_unstable();
    candidates.dedup();
    let prefix = format!("{identifier}.");
    let mut running = candidates.iter().filter_map(|name| {
        let suffix = name.strip_prefix(&prefix)?;
        if suffix.len() != 16 || !suffix.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let (pid, process) = instance(name)?;
        let path = program(&process)?;
        let parent = path.parent()?;
        (legacy_identifier(parent, identifier).ok().as_ref() == Some(name))
            .then(|| (pid, process, parent.to_owned()))
    });
    let Some((pid, process, source)) = running.next() else {
        return Ok(None);
    };
    if running.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Multiple older portable copies are running",
        ));
    }
    if !close(pid, &process) {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok(Some(source))
}

unsafe extern "system" fn legacy_windows(window: HWND, list: LPARAM) -> BOOL {
    let mut name = [0; 256];
    // SAFETY: name is a writable buffer and list points to the caller's live vector.
    unsafe {
        let len = GetClassNameW(window, &mut name) as usize;
        if let Ok(class) = String::from_utf16(&name[..len])
            && let Some(identifier) = class.strip_suffix("-sic")
        {
            (&mut *(list.0 as *mut Vec<String>)).push(identifier.to_owned());
        }
    }
    true.into()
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
