use auto_launch::{AutoLaunchBuilder, WindowsEnableMode};
use windows::{
    Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW},
    core::{HSTRING, w},
};

pub(super) use auto_launch::AutoLaunch as Login;

pub(super) fn login(app: &tauri::AppHandle) -> Option<Login> {
    AutoLaunchBuilder::new()
        .set_app_name(&app.package_info().name)
        .set_app_path(std::env::current_exe().ok()?.to_str()?)
        // An elevated run must not register the app for every user of the PC.
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .build()
        .ok()
}

/// Whether the player turned the entry off in Task Manager or in the Windows settings.
pub(super) fn is_refused(app: &tauri::AppHandle, _: Option<bool>) -> bool {
    let name = HSTRING::from(&app.package_info().name);
    let mut state = [0u8; 12];
    let mut size = state.len() as u32;
    // SAFETY: `state` and `size` live during the call, and `size` holds the length of `state`.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
            &name,
            RRF_RT_REG_BINARY,
            None,
            Some(state.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    // Windows sets the lowest bit for an entry that is off.
    read.is_ok() && size > 0 && state[0] & 1 == 1
}
