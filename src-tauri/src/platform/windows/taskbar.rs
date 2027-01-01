use std::sync::{
    LazyLock,
    atomic::{AtomicU32, Ordering},
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            FindWindowW, IsHungAppWindow, RegisterWindowMessageW, SendMessageW,
        },
    },
    core::w,
};

/// Explorer sends it at its start, and Windows 10 also after a change of the scale. Every tray icon is then added again.
pub(super) static CREATED: LazyLock<u32> = LazyLock::new(|| {
    // SAFETY: the name is static.
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
});
static ANNOUNCEMENTS: AtomicU32 = AtomicU32::new(0);

pub(super) fn on_created() {
    ANNOUNCEMENTS.fetch_add(1, Ordering::Relaxed);
}

/// Every announcement counts as another one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Taskbar(isize, u32);

/// None without a taskbar that answers. A call to one that hangs would block the overlay.
pub fn current() -> Option<Taskbar> {
    // SAFETY: both strings are static, and a window that is gone only makes the calls fail.
    unsafe {
        let window = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        (!IsHungAppWindow(window).as_bool())
            .then(|| Taskbar(window.0 as isize, ANNOUNCEMENTS.load(Ordering::Relaxed)))
    }
}

/// Tells the window of a tray icon to add its icon, as a new taskbar does.
pub fn announce(window: isize) {
    // SAFETY: the message has no arguments.
    unsafe { SendMessageW(HWND(window as _), *CREATED, None::<WPARAM>, None::<LPARAM>) };
}
