use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    UI::WindowsAndMessaging::{GetCursorPos, PostMessageW, WM_APP},
};

use crate::platform::{PhysicalRect, WindowError};

/// `wParam` is 1 inside a region and 0 outside. `lParam` is the generation of the sampler.
pub(super) const CROSSED: u32 = WM_APP + 0x76;

const INTERVAL: Duration = Duration::from_millis(8);

#[derive(Default)]
struct Shared {
    regions: Mutex<Vec<PhysicalRect>>,
    stopped: AtomicBool,
}

/// Posts [`CROSSED`] for the first sample and for each boundary crossing until dropped.
pub(super) struct Hover(Arc<Shared>);

impl Hover {
    pub(super) fn start(
        window: HWND,
        generation: isize,
        regions: Vec<PhysicalRect>,
    ) -> Result<Self, WindowError> {
        let shared = Arc::new(Shared {
            regions: Mutex::new(regions),
            ..Default::default()
        });
        let worker = Arc::clone(&shared);
        let window = window.0 as isize;
        thread::Builder::new()
            .name("hover".into())
            .spawn(move || run(window, generation, &worker))
            .map_err(|error| WindowError::Native(error.raw_os_error().unwrap_or_default()))?;
        Ok(Self(shared))
    }

    pub(super) fn update(&self, regions: Vec<PhysicalRect>) {
        *lock(&self.0) = regions;
    }
}

impl Drop for Hover {
    fn drop(&mut self) {
        self.0.stopped.store(true, Ordering::Relaxed);
    }
}

fn lock(shared: &Shared) -> std::sync::MutexGuard<'_, Vec<PhysicalRect>> {
    shared
        .regions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn run(window: isize, generation: isize, shared: &Shared) {
    let window = HWND(window as _);
    let mut reported = None;
    while !shared.stopped.load(Ordering::Relaxed) {
        if let Some(pointer) = pointer(window) {
            let inside = contains(&lock(shared), pointer);
            if reported != Some(inside) {
                let state = WPARAM(usize::from(inside));
                // SAFETY: The message carries no pointers and the call accepts a stale handle.
                let posted =
                    unsafe { PostMessageW(Some(window), CROSSED, state, LPARAM(generation)) };
                if posted.is_ok() {
                    reported = Some(inside);
                }
            }
        }
        thread::sleep(INTERVAL);
    }
}

fn pointer(window: HWND) -> Option<POINT> {
    let mut point = POINT::default();
    // SAFETY: `point` is writable for both calls, which accept a stale handle.
    unsafe {
        GetCursorPos(&mut point).ok()?;
        ScreenToClient(window, &mut point)
            .as_bool()
            .then_some(point)
    }
}

fn contains(regions: &[PhysicalRect], point: POINT) -> bool {
    let within = |value: i32, start: i32, length: u32| {
        value >= start && i64::from(value) < i64::from(start) + i64::from(length)
    };
    regions.iter().any(|region| {
        within(point.x, region.x, region.width) && within(point.y, region.y, region.height)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_edges_are_half_open() {
        let strip = [PhysicalRect {
            x: 0,
            y: 0,
            width: 520,
            height: 1,
        }];
        assert!(contains(&strip, POINT { x: 519, y: 0 }));
        assert!(!contains(&strip, POINT { x: 520, y: 0 }));
        assert!(!contains(&strip, POINT { x: 0, y: 1 }));
        assert!(!contains(&strip, POINT { x: -1, y: 0 }));
    }
}
