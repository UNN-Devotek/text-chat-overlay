use std::{cell::Cell, rc::Rc};

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            ChangeWindowMessageFilterEx, EVENT_SYSTEM_FOREGROUND, MSGFLT_ALLOW, SPI_SETWORKAREA,
            SWP_NOACTIVATE, SetTimer, WA_INACTIVE, WINDOWPOS, WINEVENT_OUTOFCONTEXT, WM_ACTIVATE,
            WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_NCDESTROY,
            WM_SETTINGCHANGE, WM_TIMER, WM_WINDOWPOSCHANGED, WM_WINDOWPOSCHANGING,
        },
    },
};

use super::{
    hover, last_error,
    overlay::{OverlayEvent, RAISE_DELAY_MS, RAISE_TIMER, State},
    taskbar,
};
use crate::platform::WindowError;

const SUBCLASS: usize = 0x7601;

pub(super) fn install(state: &Rc<State>) -> Result<(), WindowError> {
    // Windows keeps messages of Explorer from an elevated window. Without the permission only a new taskbar counts.
    // SAFETY: The call takes no pointers.
    let _ =
        unsafe { ChangeWindowMessageFilterEx(state.hwnd, *taskbar::CREATED, MSGFLT_ALLOW, None) };
    let reference = Rc::into_raw(Rc::clone(state));
    // SAFETY: `reference` stays valid until the procedure releases it on WM_NCDESTROY.
    let installed =
        unsafe { SetWindowSubclass(state.hwnd, Some(procedure), SUBCLASS, reference as usize) };
    if installed.as_bool() {
        return Ok(());
    }
    // SAFETY: The rejected registration did not take the reference created above.
    drop(unsafe { Rc::from_raw(reference) });
    Err(last_error())
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    reference: usize,
) -> LRESULT {
    let reference = reference as *const State;
    if message == WM_NCDESTROY {
        // SAFETY: This is the last message, so the reference from `install` is released once.
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(procedure), SUBCLASS);
            drop(Rc::from_raw(reference));
            return DefSubclassProc(hwnd, message, wparam, lparam);
        }
    }
    // SAFETY: `install` holds this reference until WM_NCDESTROY.
    let state = unsafe { &*reference };
    match message {
        WM_WINDOWPOSCHANGING if state.passive.get() => {
            // SAFETY: For this message `lParam` points to a writable WINDOWPOS.
            unsafe { (*(lparam.0 as *mut WINDOWPOS)).flags |= SWP_NOACTIVATE };
        }
        WM_TIMER if wparam.0 == RAISE_TIMER => {
            state.on_raise_timer();
            return LRESULT(0);
        }
        hover::CROSSED => {
            state.on_crossed(wparam.0 == 1, lparam.0);
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: The arguments are those of the current message.
    let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
    match message {
        WM_WINDOWPOSCHANGED => state.on_position_changed(),
        WM_ENTERSIZEMOVE => state.on_gesture(true),
        WM_EXITSIZEMOVE => state.on_gesture(false),
        WM_ACTIVATE => {
            let active = wparam.0 as u32 & 0xffff != WA_INACTIVE;
            let minimized = wparam.0 as u32 >> 16 != 0;
            state.emit(OverlayEvent::Activated(active && !minimized));
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => state.emit(OverlayEvent::DisplaysChanged),
        WM_SETTINGCHANGE if wparam.0 == SPI_SETWORKAREA.0 as usize => {
            state.emit(OverlayEvent::DisplaysChanged);
        }
        created if created == *taskbar::CREATED => taskbar::on_created(),
        _ => {}
    }
    result
}

thread_local! {
    static HOOKED: Cell<HWND> = Cell::default();
}

/// Raises the window shortly after each foreground change.
pub(super) struct ForegroundHook(HWINEVENTHOOK);

impl ForegroundHook {
    pub(super) fn install(hwnd: HWND) -> Result<Self, WindowError> {
        HOOKED.set(hwnd);
        // SAFETY: The out-of-context callback is a static function that runs on this thread.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        match hook.is_invalid() {
            true => Err(last_error()),
            false => Ok(Self(hook)),
        }
    }
}

impl Drop for ForegroundHook {
    fn drop(&mut self) {
        // SAFETY: This value owns the hook, which the same thread installed.
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

unsafe extern "system" fn foreground_changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    // SAFETY: The timer has no callback and posts to a window of this thread.
    unsafe { SetTimer(Some(HOOKED.get()), RAISE_TIMER, RAISE_DELAY_MS, None) };
}
