//! Win32 and WebView2 implementation of the platform boundary.
#![cfg(feature = "desktop")]

mod foreground;
mod geometry;
mod hover;
mod overlay;
mod process;
mod subclass;
mod webview;

pub use foreground::WindowsForeground;
pub use geometry::{Display, Placement, ShowState};
pub use overlay::{OverlayEvent, WindowsOverlay};
pub use process::WindowsGameDetector;

use windows::core::Error;

use super::WindowError;

fn native(error: Error) -> WindowError {
    WindowError::Native(error.code().0)
}

fn last_error() -> WindowError {
    native(Error::from_thread())
}
