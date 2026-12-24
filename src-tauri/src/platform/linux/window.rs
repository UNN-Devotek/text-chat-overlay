use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gtk::cairo::{RectangleInt, Region};
use gtk::gdk::{self, ModifierType, WindowState};
use gtk::glib::{self, ControlFlow, Propagation};
use gtk::prelude::*;

use super::foreground::owner;
use super::session::{Desktop, Session};
use super::stacking::LiveMapping;
use super::x11::X11;
use super::{WM_CLASS, is_game_class};
use crate::platform::{InputSurface, OverlayWindow, Owner, PhysicalRect, Target, WindowError};

const RAISE_INTERVAL: Duration = Duration::from_secs(3);
const HANDLED_LIMIT: Duration = Duration::from_millis(200);
const BUTTONS: ModifierType = ModifierType::BUTTON1_MASK
    .union(ModifierType::BUTTON2_MASK)
    .union(ModifierType::BUTTON3_MASK);

pub struct X11Window {
    window: gtk::ApplicationWindow,
    x11: X11,
    presence: Rc<Presence>,
}

struct Presence {
    /// KWin on Wayland keeps the order through the script or the rule.
    raises_periodically: bool,
    topmost: Cell<bool>,
    maps: Cell<u32>,
    live: LiveMapping,
    timer: RefCell<Option<glib::SourceId>>,
}

impl X11Window {
    /// Call once on the GTK thread after Tauri created the hidden window.
    pub fn new(window: gtk::ApplicationWindow, session: Session) -> Result<Self, WindowError> {
        let x11 = X11::new(&window.display())?;
        window.connect_realize(set_class);
        if window.is_realized() {
            set_class(&window);
        } else {
            window.realize();
        }
        window.set_focus_on_map(false);
        window.stick();
        let presence = Rc::new(Presence {
            raises_periodically: session.desktop != Desktop::KwinWayland,
            topmost: Cell::new(false),
            maps: Cell::new(0),
            live: LiveMapping::default(),
            timer: RefCell::new(None),
        });
        presence.follow(&window);
        Ok(Self {
            window,
            x11,
            presence,
        })
    }

    /// Without composition the surface cannot be transparent.
    pub fn is_composited(&self) -> bool {
        GtkWindowExt::screen(&self.window).is_some_and(|screen| screen.is_composited())
    }

    /// The number of the current map. None while hidden.
    pub fn mapping(&self) -> Option<u32> {
        self.window.is_mapped().then(|| self.presence.maps.get())
    }

    /// Follows `mapping` for `spawn_stacking`.
    pub fn live_mapping(&self) -> LiveMapping {
        self.presence.live.clone()
    }

    pub fn has_input_focus(&self) -> Result<bool, WindowError> {
        self.x11.has_input_focus(self.x11_window()?.xid())
    }

    /// Reads the active window without a helper. Use it to verify an activation.
    pub fn foreground(&self) -> Result<Owner, WindowError> {
        let Some(active) = self.x11.active_window()? else {
            return Ok(Owner::Unidentified);
        };
        if active == self.x11_window()?.xid() {
            return Ok(Owner::Overlay);
        }
        let class = self.x11.class(active).unwrap_or_default();
        Ok(owner(&class))
    }

    /// Root coordinates, the same space as the overlay position. `NotFound` means that the output
    /// of the game is unknown.
    pub fn game_rect(&self) -> Result<PhysicalRect, WindowError> {
        self.x11.find_window(is_game_class).map(|(_, rect)| rect)
    }

    /// A captured gesture ends at the first sample without a pressed button.
    pub fn has_pressed_button(&self) -> bool {
        has_pressed_button(&self.window)
    }

    /// A window that is mapped or unmapped again before the window manager handled the last change
    /// can end up visible but unmanaged, so that it gets neither the focus nor its place (ICCCM
    /// 4.1.4).
    fn await_window_manager(&self, managed: bool) -> Result<(), WindowError> {
        let window = self.x11_window()?.xid();
        let deadline = Instant::now() + HANDLED_LIMIT;
        while self.x11.is_managed(window)? != managed && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }

    fn x11_window(&self) -> Result<gdkx11::X11Window, WindowError> {
        self.window
            .window()
            .and_then(|window| window.downcast().ok())
            .ok_or(WindowError::NotFound)
    }
}

impl OverlayWindow for X11Window {
    fn show_passive(&self) -> Result<(), WindowError> {
        if is_minimized(&self.window) {
            // Window managers may focus a window that is restored, but not one that is new.
            self.hide()?;
        }
        if !self.window.is_mapped() {
            self.await_window_manager(false)?;
        }
        self.window.deiconify();
        self.window.show_all();
        Ok(())
    }

    fn hide(&self) -> Result<(), WindowError> {
        if self.window.is_mapped() {
            self.await_window_manager(true)?;
        }
        let position = (!self.window.is_maximized()).then(|| self.window.position());
        self.window.hide();
        if let Some((x, y)) = position {
            // Window managers place a window again on each map unless it asks for a position.
            self.window.move_(x, y);
        }
        Ok(())
    }

    fn minimize(&self) -> Result<(), WindowError> {
        self.window.iconify();
        Ok(())
    }

    fn restore(&self) -> Result<(), WindowError> {
        if is_minimized(&self.window) {
            self.show_passive()
        } else {
            Ok(())
        }
    }

    fn toggle_maximize(&self) -> Result<(), WindowError> {
        if self.window.is_maximized() {
            self.window.unmaximize();
        } else {
            self.window.maximize();
        }
        Ok(())
    }

    fn set_topmost(&self, enabled: bool) -> Result<(), WindowError> {
        self.presence.topmost.set(enabled);
        self.window.set_keep_above(enabled);
        self.presence.raise(&self.window);
        Ok(())
    }

    fn set_focusable(&self, enabled: bool) -> Result<(), WindowError> {
        self.window.set_accept_focus(enabled);
        Ok(())
    }

    fn activate(&self, target: Target) -> Result<(), WindowError> {
        let overlay = self.x11_window()?;
        let window = match target {
            Target::Overlay => {
                // The player's own request ends manual click-through. Tao also refuses focus
                // until the first frame.
                self.set_focusable(true)?;
                overlay.xid()
            }
            Target::Game => self.x11.find_window(is_game_class)?.0,
        };
        self.x11.request_activation(window, &overlay)
    }

    fn apply(&self, surface: InputSurface) -> Result<(), WindowError> {
        let region = match surface {
            InputSurface::Whole => None,
            InputSurface::Empty => Some(Region::create()),
            InputSurface::Regions(rects) => {
                let scale = self.window.scale_factor();
                let rects: Vec<_> = rects.iter().map(|rect| logical(rect, scale)).collect();
                Some(Region::create_rectangles(&rects))
            }
        };
        self.window.input_shape_combine_region(region.as_ref());
        Ok(())
    }
}

impl Presence {
    fn follow(self: &Rc<Self>, window: &gtk::ApplicationWindow) {
        let presence = Rc::downgrade(self);
        window.connect_map(move |window| {
            if let Some(presence) = presence.upgrade() {
                presence.maps.set(presence.maps.get().wrapping_add(1));
                presence.live.set(Some(presence.maps.get()));
                presence.raise(window);
                presence.start_timer(window);
            }
        });
        let presence = Rc::downgrade(self);
        window.connect_unmap(move |_| {
            if let Some(presence) = presence.upgrade() {
                presence.live.set(None);
                presence.stop_timer();
            }
        });
        let presence = Rc::downgrade(self);
        window.connect_window_state_event(move |window, event| {
            let restored = event.changed_mask().contains(WindowState::ICONIFIED)
                && !event.new_window_state().contains(WindowState::ICONIFIED);
            if let Some(presence) = presence.upgrade().filter(|_| restored) {
                presence.raise(window);
            }
            Propagation::Proceed
        });
    }

    fn raise(&self, window: &gtk::ApplicationWindow) {
        if !self.topmost.get() || !window.is_mapped() {
            return;
        }
        window.set_keep_above(true);
        if let Some(window) = window.window() {
            window.raise();
        }
    }

    fn start_timer(self: &Rc<Self>, window: &gtk::ApplicationWindow) {
        self.stop_timer();
        if !self.raises_periodically {
            return;
        }
        let presence: Weak<Self> = Rc::downgrade(self);
        let window = window.downgrade();
        let timer = glib::timeout_add_local(RAISE_INTERVAL, move || {
            let (Some(presence), Some(window)) = (presence.upgrade(), window.upgrade()) else {
                return ControlFlow::Break;
            };
            if !is_minimized(&window) && !has_pressed_button(&window) {
                presence.raise(&window);
            }
            ControlFlow::Continue
        });
        self.timer.replace(Some(timer));
    }

    fn stop_timer(&self) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
    }
}

fn set_class(window: &gtk::ApplicationWindow) {
    if let Some(window) = window.window() {
        let class = format!("{WM_CLASS}\0{WM_CLASS}\0");
        gdk::property_change(
            &window,
            &gdk::Atom::intern("WM_CLASS"),
            &gdk::Atom::intern("STRING"),
            8,
            gdk::PropMode::Replace,
            gdk::ChangeData::UChars(class.as_bytes()),
        );
    }
}

fn is_minimized(window: &gtk::ApplicationWindow) -> bool {
    window
        .window()
        .is_some_and(|window| window.state().contains(WindowState::ICONIFIED))
}

fn has_pressed_button(window: &gtk::ApplicationWindow) -> bool {
    let pointer = window
        .display()
        .default_seat()
        .and_then(|seat| seat.pointer());
    let (Some(window), Some(pointer)) = (window.window(), pointer) else {
        return false;
    };
    window.device_position(&pointer).3.intersects(BUTTONS)
}

/// Rounds outward.
fn logical(rect: &PhysicalRect, scale: i32) -> RectangleInt {
    let edge = |start: i32, size: u32| {
        let end = i64::from(start) + i64::from(size);
        let scale = i64::from(scale);
        let start = i64::from(start).div_euclid(scale);
        let end = -(-end).div_euclid(scale);
        (start as i32, (end - start) as i32)
    };
    let (x, width) = edge(rect.x, rect.width);
    let (y, height) = edge(rect.y, rect.height);
    RectangleInt::new(x, y, width, height)
}

#[cfg(test)]
#[path = "../../../../tests/overlay/platform/linux/window/tests.rs"]
mod tests;
