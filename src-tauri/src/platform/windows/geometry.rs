use tauri::WebviewWindow;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    UI::WindowsAndMessaging::{
        GetClientRect, GetWindowPlacement, GetWindowRect, IsIconic, IsZoomed, WINDOWPLACEMENT,
    },
};

use super::{native, overlay::gone};
use crate::platform::{PhysicalRect, WindowError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowState {
    Normal,
    Snapped,
    Maximized,
    Minimized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub bounds: PhysicalRect,
    pub state: ShowState,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub bounds: PhysicalRect,
    pub work_area: PhysicalRect,
    pub scale: f64,
    pub primary: bool,
}

pub(super) fn placement(hwnd: HWND) -> Result<Placement, WindowError> {
    let mut rect = RECT::default();
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: Both structures are writable and `placement` has its size set.
    unsafe {
        GetWindowRect(hwnd, &mut rect).map_err(native)?;
        GetWindowPlacement(hwnd, &mut placement).map_err(native)?;
    }
    let mut bounds = physical(rect);
    let restored = physical(placement.rcNormalPosition);
    // SAFETY: Both calls accept any window handle.
    let (minimized, maximized) = unsafe { (IsIconic(hwnd).as_bool(), IsZoomed(hwnd).as_bool()) };
    let state = if minimized {
        ShowState::Minimized
    } else if maximized {
        // The outer rectangle includes borders beyond the screen.
        bounds = client_area(hwnd)?;
        ShowState::Maximized
    // Windows keeps the restored size while a window is snapped. The restored position uses
    // work area coordinates and is not comparable.
    } else if (restored.width, restored.height) != (bounds.width, bounds.height) {
        ShowState::Snapped
    } else {
        ShowState::Normal
    };
    Ok(Placement { bounds, state })
}

fn client_area(hwnd: HWND) -> Result<PhysicalRect, WindowError> {
    let (mut rect, mut origin) = (RECT::default(), POINT::default());
    // SAFETY: Both structures are writable and the calls accept any window handle.
    unsafe {
        GetClientRect(hwnd, &mut rect).map_err(native)?;
        ClientToScreen(hwnd, &mut origin).ok().map_err(native)?;
    }
    Ok(PhysicalRect {
        x: origin.x,
        y: origin.y,
        ..physical(rect)
    })
}

pub(super) fn displays(window: &WebviewWindow) -> Result<Vec<Display>, WindowError> {
    let monitors = window.available_monitors().map_err(gone)?;
    let displays = monitors.iter().map(|monitor| {
        let (position, size, work) = (monitor.position(), monitor.size(), monitor.work_area());
        Display {
            bounds: PhysicalRect {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            },
            work_area: PhysicalRect {
                x: work.position.x,
                y: work.position.y,
                width: work.size.width,
                height: work.size.height,
            },
            scale: monitor.scale_factor(),
            // Windows places the origin of the desktop on the primary monitor.
            primary: (position.x, position.y) == (0, 0),
        }
    });
    Ok(displays.collect())
}

fn physical(rect: RECT) -> PhysicalRect {
    PhysicalRect {
        x: rect.left,
        y: rect.top,
        width: rect.right.abs_diff(rect.left),
        height: rect.bottom.abs_diff(rect.top),
    }
}
