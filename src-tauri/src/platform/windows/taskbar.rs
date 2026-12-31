use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            FindWindowW, IsHungAppWindow, RegisterWindowMessageW, SendMessageW,
        },
    },
    core::w,
};

/// Every start of Explorer creates another one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Taskbar(isize);

/// None without a taskbar that answers. A call to one that hangs would block the overlay.
pub fn current() -> Option<Taskbar> {
    // SAFETY: both strings are static, and a window that is gone only makes the calls fail.
    unsafe {
        let window = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        (!IsHungAppWindow(window).as_bool()).then_some(Taskbar(window.0 as isize))
    }
}

/// Tells the window of a tray icon to add its icon, as a new taskbar does.
pub fn announce(window: isize) {
    // SAFETY: the message has no arguments, and its name is static.
    unsafe {
        let created = RegisterWindowMessageW(w!("TaskbarCreated"));
        SendMessageW(HWND(window as _), created, None::<WPARAM>, None::<LPARAM>);
    }
}
