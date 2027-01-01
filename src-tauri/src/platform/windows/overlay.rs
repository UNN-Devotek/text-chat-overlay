use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use tauri::{UserAttentionType, Webview, WebviewWindow};
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DwmSetWindowAttribute},
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
            WindowsAndMessaging::{
                DestroyWindow, FindWindowExW, GWL_EXSTYLE, GetWindowLongW,
                GetWindowThreadProcessId, HWND_TOPMOST, IsIconic, IsWindowVisible, KillTimer,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetTimer,
                SetWindowPos, WS_EX_TRANSPARENT,
            },
        },
    },
    core::w,
};

use super::{
    foreground,
    geometry::{self, Display, Placement, ShowState},
    hover::Hover,
    last_error, native, subclass,
    subclass::ForegroundHook,
    webview,
};
use crate::platform::{InputSurface, OverlayWindow, PhysicalRect, Target, WindowError};

pub(super) const RAISE_TIMER: usize = 0x7601;
pub(super) const RAISE_DELAY_MS: u32 = 50;

/// Delivered on the main thread, also from inside calls of [`WindowsOverlay`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayEvent {
    /// Visible and not minimized. `false` discards the input regions.
    Presented(bool),
    Activated(bool),
    /// A native move or resize.
    GestureStarted,
    /// Also follows a cancelled gesture.
    GestureEnded,
    /// Topology, work area or scale.
    DisplaysChanged,
    /// The pointer entered an input region.
    RegionEntered,
    /// The page is gone until a reload.
    RendererExited,
    /// The webview cannot recover in this window.
    BrowserExited,
}

/// Use only on the main thread.
pub struct WindowsOverlay(Rc<State>);

pub(super) struct State {
    pub(super) window: WebviewWindow,
    pub(super) hwnd: HWND,
    pub(super) passive: Cell<bool>,
    moving: Cell<bool>,
    topmost: Cell<bool>,
    focusable: Cell<bool>,
    presented: Cell<bool>,
    foreground_hook: RefCell<Option<ForegroundHook>>,
    regions: RefCell<Vec<PhysicalRect>>,
    hover: RefCell<Option<Hover>>,
    hover_generation: Cell<isize>,
    on_event: Box<dyn Fn(OverlayEvent)>,
}

impl WindowsOverlay {
    /// Call once for the hidden window, after its webview exists.
    pub fn attach(
        window: WebviewWindow,
        on_event: impl Fn(OverlayEvent) + 'static,
    ) -> Result<Self, WindowError> {
        let hwnd = window.hwnd().map_err(gone)?;
        // SAFETY: Both calls take no pointers and accept any window handle.
        let is_own_thread = unsafe { GetWindowThreadProcessId(hwnd, None) == GetCurrentThreadId() };
        if !is_own_thread {
            return Err(WindowError::Denied);
        }
        let state = Rc::new(State {
            window,
            hwnd,
            passive: Cell::new(false),
            moving: Cell::new(false),
            topmost: Cell::new(false),
            focusable: Cell::new(true),
            presented: Cell::new(false),
            foreground_hook: RefCell::new(None),
            regions: RefCell::new(Vec::new()),
            hover: RefCell::new(None),
            hover_generation: Cell::new(0),
            on_event: Box::new(on_event),
        });
        remove_border(hwnd);
        leave_edges_to_the_page(hwnd);
        webview::attach(&state)?;
        subclass::install(&state)?;
        Ok(Self(state))
    }

    pub fn placement(&self) -> Result<Placement, WindowError> {
        geometry::placement(self.0.hwnd)
    }

    pub fn unsnap(&self) -> Result<(), WindowError> {
        if !self.0.is_presented() || self.placement()?.state != ShowState::Snapped {
            return Ok(());
        }
        let outer = self.0.passive.replace(true);
        let result = geometry::unsnap(self.0.hwnd);
        self.0.passive.set(outer);
        result
    }

    /// Tao reports a focused webview as a blurred window.
    pub fn is_focused(&self) -> bool {
        foreground::is_foreground(self.0.hwnd)
    }

    /// Checks both buttons, because the player can swap them.
    pub fn has_pressed_button(&self) -> bool {
        [VK_LBUTTON, VK_RBUTTON]
            .iter()
            // SAFETY: The call takes no pointers.
            .any(|key| unsafe { GetAsyncKeyState(key.0.into()) } < 0)
    }

    pub fn displays(&self) -> Result<Vec<Display>, WindowError> {
        geometry::displays(&self.0.window)
    }

    /// Changes the window without giving it focus.
    pub fn change(
        &self,
        change: impl FnOnce(&WebviewWindow) -> tauri::Result<()>,
    ) -> Result<(), WindowError> {
        self.0.change(change)
    }
}

impl OverlayWindow for WindowsOverlay {
    fn show_passive(&self) -> Result<(), WindowError> {
        let state = &self.0;
        state.change(|window| {
            let shown = window
                .set_focusable(false)
                .and_then(|()| window.show())
                // Tao would show and hide a hidden window again if this came first.
                .and_then(|()| match state.is_minimized() {
                    true => window.unminimize(),
                    false => Ok(()),
                });
            window.set_focusable(state.focusable.get()).and(shown)
        })?;
        if !state.is_presented() {
            return Err(last_error());
        }
        state.raise()
    }

    fn hide(&self) -> Result<(), WindowError> {
        self.0.change(WebviewWindow::hide)?;
        match self.0.is_visible() {
            true => Err(last_error()),
            false => Ok(()),
        }
    }

    fn minimize(&self) -> Result<(), WindowError> {
        self.0.change(WebviewWindow::minimize)?;
        match self.0.is_minimized() {
            true => Ok(()),
            false => Err(last_error()),
        }
    }

    fn restore(&self) -> Result<(), WindowError> {
        match self.0.is_minimized() {
            true => self.show_passive(),
            false => Ok(()),
        }
    }

    fn toggle_maximize(&self) -> Result<(), WindowError> {
        self.0.change(|window| match window.is_maximized()? {
            true => window.unmaximize(),
            false => window.maximize(),
        })
    }

    fn set_topmost(&self, enabled: bool) -> Result<(), WindowError> {
        self.0.topmost.set(enabled);
        self.0.change(|window| window.set_always_on_top(enabled))?;
        self.0.raise()
    }

    fn set_focusable(&self, enabled: bool) -> Result<(), WindowError> {
        self.0.focusable.set(enabled);
        self.0.change(|window| window.set_focusable(enabled))
    }

    fn activate(&self, target: Target) -> Result<(), WindowError> {
        match target {
            Target::Overlay => self.0.activate(),
            Target::Game => foreground::activate_game(),
        }
    }

    fn apply(&self, surface: InputSurface) -> Result<(), WindowError> {
        match surface {
            InputSurface::Whole => self.0.set_surface(false),
            InputSurface::Regions(regions) if !regions.is_empty() => self.0.set_regions(regions),
            InputSurface::Empty | InputSurface::Regions(_) => self.0.set_surface(true),
        }
    }
}

impl State {
    pub(super) fn emit(&self, event: OverlayEvent) {
        (self.on_event)(event);
    }

    /// Tao ends each style change of a visible window with an activating `ShowWindow`.
    fn change(
        &self,
        change: impl FnOnce(&WebviewWindow) -> tauri::Result<()>,
    ) -> Result<(), WindowError> {
        let outer = self.passive.replace(true);
        // Tao misses minimize and restore by the shell. With a stale flag it writes styles that
        // make a minimized window unrestorable. These calls then only correct the flag.
        let synced = match self.is_minimized() {
            true => self.window.minimize(),
            false => self.window.unminimize(),
        };
        let result = synced.and_then(|()| change(&self.window));
        self.passive.set(outer);
        result.map_err(gone)
    }

    fn activate(&self) -> Result<(), WindowError> {
        if !self.is_presented() {
            return Err(WindowError::NotFound);
        }
        // SAFETY: The call accepts any window handle. The foreground check below shows a refusal.
        let _ = unsafe { SetForegroundWindow(self.hwnd) };
        if !foreground::is_foreground(self.hwnd) {
            let attention = Some(UserAttentionType::Informational);
            self.window
                .request_user_attention(attention)
                .map_err(gone)?;
            return Err(WindowError::Denied);
        }
        let webview: &Webview = self.window.as_ref();
        webview.set_focus().map_err(gone)
    }

    pub(super) fn schedule_raise(&self) {
        // SAFETY: The timer has no callback and posts to a window of this thread.
        unsafe { SetTimer(Some(self.hwnd), RAISE_TIMER, RAISE_DELAY_MS, None) };
    }

    pub(super) fn on_raise_timer(&self) {
        self.cancel_raise();
        if let Err(error) = self.raise() {
            log::warn!(error:?; "window raise failed");
        }
    }

    fn cancel_raise(&self) {
        // SAFETY: The call accepts a timer that is not set.
        let _ = unsafe { KillTimer(Some(self.hwnd), RAISE_TIMER) };
    }

    /// Tao skips a repeated topmost request.
    fn raise(&self) -> Result<(), WindowError> {
        if !self.topmost.get() || self.moving.get() || !self.is_presented() {
            return Ok(());
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // SAFETY: The call takes no pointers.
        unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) }.map_err(native)
    }

    pub(super) fn on_gesture(&self, moving: bool) {
        self.moving.set(moving);
        if moving {
            self.emit(OverlayEvent::GestureStarted);
        } else {
            self.schedule_raise();
            self.emit(OverlayEvent::GestureEnded);
        }
    }

    pub(super) fn on_position_changed(&self) {
        let presented = self.is_presented();
        if self.presented.replace(presented) == presented {
            return;
        }
        if presented {
            match ForegroundHook::install(self.hwnd) {
                Ok(hook) => *self.foreground_hook.borrow_mut() = Some(hook),
                Err(error) => log::warn!(error:?; "foreground hook failed"),
            }
            if let Err(error) = self.start_hover() {
                log::warn!(error:?; "pointer sampling failed");
            }
            self.schedule_raise();
        } else {
            self.foreground_hook.take();
            self.cancel_raise();
            self.discard_regions();
        }
        self.emit(OverlayEvent::Presented(presented));
    }

    fn set_surface(&self, ignored: bool) -> Result<(), WindowError> {
        self.discard_regions();
        self.set_ignored(ignored)
    }

    fn set_regions(&self, regions: Vec<PhysicalRect>) -> Result<(), WindowError> {
        self.regions.replace(regions.clone());
        if let Some(hover) = &*self.hover.borrow() {
            hover.update(regions);
            return Ok(());
        }
        match self.is_presented() {
            true => self.start_hover(),
            false => Ok(()),
        }
    }

    fn start_hover(&self) -> Result<(), WindowError> {
        let regions = self.regions.borrow().clone();
        if regions.is_empty() {
            return Ok(());
        }
        let generation = self.next_hover_generation();
        let hover = Hover::start(self.hwnd, generation, regions)?;
        self.hover.replace(Some(hover));
        Ok(())
    }

    fn discard_regions(&self) {
        self.next_hover_generation();
        self.hover.take();
        self.regions.take();
    }

    fn next_hover_generation(&self) -> isize {
        let next = self.hover_generation.get().wrapping_add(1);
        self.hover_generation.set(next);
        next
    }

    pub(super) fn on_crossed(&self, inside: bool, generation: isize) {
        if generation != self.hover_generation.get() {
            return;
        }
        if let Err(error) = self.set_ignored(!inside) {
            log::warn!(error:?; "input routing failed");
        } else if inside {
            self.emit(OverlayEvent::RegionEntered);
        }
    }

    fn set_ignored(&self, ignored: bool) -> Result<(), WindowError> {
        self.change(|window| window.set_ignore_cursor_events(ignored))?;
        // Tao writes no styles while minimized and does not repeat the change after a restore.
        if self.is_minimized() || self.is_ignored() == ignored {
            return Ok(());
        }
        self.change(|window| {
            let focusable = self.focusable.get();
            let written = window.set_focusable(!focusable);
            window.set_focusable(focusable).and(written)
        })?;
        match self.is_ignored() == ignored {
            true => Ok(()),
            false => Err(last_error()),
        }
    }

    fn is_ignored(&self) -> bool {
        // SAFETY: The call reads a style value of any window handle.
        let style = unsafe { GetWindowLongW(self.hwnd, GWL_EXSTYLE) } as u32;
        style & WS_EX_TRANSPARENT.0 != 0
    }

    fn is_visible(&self) -> bool {
        // SAFETY: The call accepts any window handle.
        unsafe { IsWindowVisible(self.hwnd) }.as_bool()
    }

    fn is_minimized(&self) -> bool {
        // SAFETY: The call accepts any window handle.
        unsafe { IsIconic(self.hwnd) }.as_bool()
    }

    fn is_presented(&self) -> bool {
        self.is_visible() && !self.is_minimized()
    }
}

/// On the main thread Tauri fails only after the window or the event loop has ended.
pub(super) fn gone(_: tauri::Error) -> WindowError {
    WindowError::NotFound
}

/// Tauri covers the outer 4 px of the window with a child that starts a native resize. That is too
/// narrow to hit, and it hides those pixels from the resize handles of the page.
fn leave_edges_to_the_page(hwnd: HWND) {
    let class = w!("TAURI_DRAG_RESIZE_BORDERS");
    // SAFETY: The class name is static, and the child belongs to this thread.
    let removed = unsafe {
        FindWindowExW(Some(hwnd), None, class, None).and_then(|border| DestroyWindow(border))
    };
    if let Err(error) = removed {
        log::warn!(error:?; "native resize border kept");
    }
}

fn remove_border(hwnd: HWND) {
    let color = DWMWA_COLOR_NONE;
    // SAFETY: The pointer and size describe `color`, which outlives the call.
    // Windows 10 has no such border and rejects the attribute.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&raw const color).cast(),
            size_of_val(&color) as u32,
        )
    };
}
