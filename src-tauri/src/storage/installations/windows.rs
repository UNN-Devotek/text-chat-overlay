use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS},
        System::{
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW},
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
    },
    core::{PWSTR, w},
};

use super::GAME_EXECUTABLES;

const MAX_PATH_UNITS: usize = 32_768;

pub fn steam_roots() -> Vec<PathBuf> {
    let program_files = ["ProgramFiles(x86)", "ProgramFiles"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|folder| Path::new(&folder).join("Steam"));
    registered_steam()
        .into_iter()
        .chain(program_files)
        .collect()
}

pub(super) fn running_folder(pid: u32) -> Option<PathBuf> {
    let executable = executable(pid)?;
    let name = executable.file_name()?;
    GAME_EXECUTABLES
        .iter()
        .any(|game| name.eq_ignore_ascii_case(game))
        .then(|| executable.parent().map(Path::to_owned))
        .flatten()
}

fn registered_steam() -> Option<PathBuf> {
    let mut buffer = vec![0u16; MAX_PATH_UNITS];
    let mut bytes = u32::try_from(size_of_val(buffer.as_slice())).ok()?;
    // SAFETY: `bytes` holds the size of `buffer`. The call writes a terminated string.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Valve\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    (status == ERROR_SUCCESS).then(|| {
        let end = buffer.iter().position(|unit| *unit == 0);
        OsString::from_wide(&buffer[..end.unwrap_or(buffer.len())]).into()
    })
}

fn executable(pid: u32) -> Option<PathBuf> {
    // SAFETY: The handle is closed once below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = vec![0u16; MAX_PATH_UNITS];
    let mut length = MAX_PATH_UNITS as u32;
    // SAFETY: `length` holds the size of `buffer` in units and receives the written length.
    let result = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
    };
    // SAFETY: `process` is open and not used again.
    let _ = unsafe { CloseHandle(process) };
    result.ok()?;
    Some(OsString::from_wide(&buffer[..length as usize]).into())
}
