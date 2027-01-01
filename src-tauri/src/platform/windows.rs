//! Win32 and WebView2 implementation of the platform boundary.
#![cfg(feature = "desktop")]

mod foreground;
mod geometry;
mod hover;
mod overlay;
mod process;
mod subclass;
pub mod taskbar;
mod update;
mod webview;

pub use foreground::WindowsForeground;
pub use geometry::{Display, Placement, ShowState};
pub use overlay::{OverlayEvent, WindowsOverlay};
pub use process::WindowsGameDetector;
pub use update::{portable_source, replace_other_build};
pub use webview::spare_memory;

use windows::core::Error;

use super::WindowError;

fn native(error: Error) -> WindowError {
    WindowError::Native(error.code().0)
}

fn last_error() -> WindowError {
    native(Error::from_thread())
}
