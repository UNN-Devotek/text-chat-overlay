use std::ffi::{CStr, CString, c_long, c_uchar, c_ulong};
use std::ptr;

use gdkx11::{X11Display, X11Window};
use gtk::gdk;
use gtk::prelude::*;
use x11_dl::xlib::{self, Xlib};

use crate::platform::{PhysicalRect, WindowError};

const SOURCE_PAGER: c_long = 2;
const MAX_ITEMS: c_long = 4_096;
/// `WM_STATE` of a hidden window. Most window managers delete the property instead.
const WITHDRAWN: c_ulong = 0;

/// Requests on the display connection of GDK. Use it only on the GTK thread.
pub struct X11 {
    xlib: Xlib,
    display: X11Display,
    connection: *mut xlib::Display,
    root: xlib::Window,
}

impl X11 {
    pub fn new(display: &gdk::Display) -> Result<Self, WindowError> {
        let display = display
            .clone()
            .downcast::<X11Display>()
            .map_err(|_| WindowError::Unsupported)?;
        let xlib = Xlib::open().map_err(|_| WindowError::Unsupported)?;
        // SAFETY: GDK owns the connection and keeps it open while `display` lives.
        let connection = unsafe { X11Display::xdisplay(&display) }.cast();
        // SAFETY: the connection is valid, see above.
        let root = unsafe { (xlib.XDefaultRootWindow)(connection) };
        Ok(Self {
            xlib,
            display,
            connection,
            root,
        })
    }

    /// Asks the window manager like a taskbar does, which also restores a minimized window.
    pub fn request_activation(
        &self,
        target: xlib::Window,
        overlay: &X11Window,
    ) -> Result<(), WindowError> {
        let time = gdkx11::x11_get_server_time(overlay);
        let mut data = xlib::ClientMessageData::new();
        data.set_long(0, SOURCE_PAGER);
        data.set_long(1, time.into());
        let message = xlib::XClientMessageEvent {
            type_: xlib::ClientMessage,
            serial: 0,
            send_event: xlib::True,
            display: self.connection,
            window: target,
            message_type: self.atom("_NET_ACTIVE_WINDOW")?,
            format: 32,
            data,
        };
        let mask = xlib::SubstructureRedirectMask | xlib::SubstructureNotifyMask;
        let sent = self.trap(|| {
            let mut event = xlib::XEvent {
                client_message: message,
            };
            // SAFETY: the event is a complete client message that lives through the call.
            unsafe {
                let sent = (self.xlib.XSendEvent)(
                    self.connection,
                    self.root,
                    xlib::False,
                    mask,
                    &mut event,
                );
                (self.xlib.XFlush)(self.connection);
                sent
            }
        })?;
        if sent == 0 {
            return Err(WindowError::Denied);
        }
        Ok(())
    }

    /// None while no X11 window is active, for example under a native Wayland window.
    pub fn active_window(&self) -> Result<Option<xlib::Window>, WindowError> {
        let windows = self.window_list("_NET_ACTIVE_WINDOW")?;
        Ok(windows.first().copied().filter(|window| *window != 0))
    }

    /// Unlike the focus events, this ignores the grab of a global shortcut.
    pub fn has_input_focus(&self, window: xlib::Window) -> Result<bool, WindowError> {
        // SAFETY: all pointers refer to live local values, and the child list is freed.
        self.trap(|| unsafe {
            let (mut focused, mut revert) = (0, 0);
            (self.xlib.XGetInputFocus)(self.connection, &mut focused, &mut revert);
            if focused == window || focused <= xlib::PointerRoot as xlib::Window {
                return focused == window;
            }
            // GTK gives the focus to a child of its window.
            let (mut root, mut parent, mut count) = (0, 0, 0);
            let mut children = ptr::null_mut();
            (self.xlib.XQueryTree)(
                self.connection,
                focused,
                &mut root,
                &mut parent,
                &mut children,
                &mut count,
            );
            if !children.is_null() {
                (self.xlib.XFree)(children.cast());
            }
            parent == window
        })
    }

    /// The largest managed window whose class matches.
    pub fn find_window(
        &self,
        is_wanted: impl Fn(&str) -> bool,
    ) -> Result<(xlib::Window, PhysicalRect), WindowError> {
        self.window_list("_NET_CLIENT_LIST")?
            .into_iter()
            .filter(|window| self.class(*window).is_some_and(|class| is_wanted(&class)))
            .filter_map(|window| Some((window, self.rect(window).ok()?)))
            .max_by_key(|(_, rect)| u64::from(rect.width) * u64::from(rect.height))
            .ok_or(WindowError::NotFound)
    }

    pub fn class(&self, window: xlib::Window) -> Option<String> {
        let mut hint = xlib::XClassHint {
            res_name: ptr::null_mut(),
            res_class: ptr::null_mut(),
        };
        // SAFETY: Xlib fills the hint with strings that this function copies and frees.
        self.trap(|| unsafe {
            if (self.xlib.XGetClassHint)(self.connection, window, &mut hint) == 0 {
                return None;
            }
            let class = (!hint.res_class.is_null()).then(|| {
                CStr::from_ptr(hint.res_class)
                    .to_string_lossy()
                    .into_owned()
            });
            for text in [hint.res_name, hint.res_class] {
                if !text.is_null() {
                    (self.xlib.XFree)(text.cast());
                }
            }
            class
        })
        .ok()?
    }

    fn rect(&self, window: xlib::Window) -> Result<PhysicalRect, WindowError> {
        // SAFETY: all pointers refer to live local values.
        let (found, rect) = self.trap(|| unsafe {
            let mut attributes = std::mem::zeroed::<xlib::XWindowAttributes>();
            let (mut x, mut y, mut child) = (0, 0, 0);
            let found = (self.xlib.XGetWindowAttributes)(self.connection, window, &mut attributes)
                != 0
                && (self.xlib.XTranslateCoordinates)(
                    self.connection,
                    window,
                    self.root,
                    0,
                    0,
                    &mut x,
                    &mut y,
                    &mut child,
                ) != 0;
            let rect = PhysicalRect {
                x,
                y,
                width: attributes.width.unsigned_abs(),
                height: attributes.height.unsigned_abs(),
            };
            (found, rect)
        })?;
        found.then_some(rect).ok_or(WindowError::NotFound)
    }

    /// True from the first map that the window manager handled until it handled the unmap.
    pub fn is_managed(&self, window: xlib::Window) -> Result<bool, WindowError> {
        let state = self.property(window, "WM_STATE", self.atom("WM_STATE")?)?;
        Ok(state.first().is_some_and(|state| *state != WITHDRAWN))
    }

    fn window_list(&self, property: &str) -> Result<Vec<xlib::Window>, WindowError> {
        self.property(self.root, property, xlib::XA_WINDOW)
    }

    /// Empty without the property, for example before the first window becomes active.
    fn property(
        &self,
        window: xlib::Window,
        property: &str,
        wanted: xlib::Atom,
    ) -> Result<Vec<c_ulong>, WindowError> {
        let property = self.atom(property)?;
        let (mut kind, mut format, mut count, mut rest) = (0, 0, 0, 0);
        let mut data: *mut c_uchar = ptr::null_mut();
        // SAFETY: Xlib returns `count` items of type long for format 32. They are copied and freed.
        self.trap(|| unsafe {
            let status = (self.xlib.XGetWindowProperty)(
                self.connection,
                window,
                property,
                0,
                MAX_ITEMS,
                xlib::False,
                wanted,
                &mut kind,
                &mut format,
                &mut count,
                &mut rest,
                &mut data,
            );
            if data.is_null() {
                return Vec::new();
            }
            let is_list = status == 0 && kind == wanted && format == 32;
            let items = if is_list {
                std::slice::from_raw_parts(data.cast::<c_ulong>(), count as usize).to_vec()
            } else {
                Vec::new()
            };
            (self.xlib.XFree)(data.cast());
            items
        })
    }

    fn atom(&self, name: &str) -> Result<xlib::Atom, WindowError> {
        let name = CString::new(name).map_err(|_| WindowError::Unsupported)?;
        // SAFETY: the name is a valid C string that lives through the call.
        Ok(unsafe { (self.xlib.XInternAtom)(self.connection, name.as_ptr(), xlib::False) })
    }

    /// An X error outside a trap ends the process. Another client can close its window any time.
    fn trap<T>(&self, request: impl FnOnce() -> T) -> Result<T, WindowError> {
        self.display.error_trap_push();
        let result = request();
        match self.display.error_trap_pop() {
            0 => Ok(result),
            code => Err(WindowError::Native(code)),
        }
    }
}
