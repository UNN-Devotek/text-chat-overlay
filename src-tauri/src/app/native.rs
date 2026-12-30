//! The native objects of one platform behind one shape.

#[cfg_attr(target_os = "linux", path = "native/linux.rs")]
#[cfg_attr(windows, path = "native/windows.rs")]
mod host;

pub(super) use host::{
    Desktop, FOREGROUND_INTERVAL, HOST, MISSING_WEBVIEW, Session, Surface, detector,
    foreground_sampler, replace_other_build, select_session, show_failure,
};

#[cfg(target_os = "linux")]
pub(super) use host::{terminated, watch_program};

pub(super) enum Event {
    /// Visibility, focus or minimization changed.
    Status,
    /// The system discarded the input regions with the window.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Dismissed,
    /// Position or size changed.
    Moved,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    GestureEnded,
    Displays,
    #[cfg_attr(windows, allow(dead_code))]
    StackingFailed,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    RegionEntered,
    RendererExited,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    BrowserExited,
}
