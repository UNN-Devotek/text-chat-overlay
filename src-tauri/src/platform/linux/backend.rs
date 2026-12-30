use std::{ffi::OsString, path::Path, sync::OnceLock};

use super::session::Session;
use crate::platform::WindowError;

const NVIDIA_DRIVER: &str = "/proc/driver/nvidia/version";
/// The WebKitGTK of the AppImage turns its renderer off on NVIDIA. It then paints over the old text
/// of a transparent page. Forced on, it needs shared memory, because GBM buffers fail there.
const NVIDIA_RENDERER: [(&str, &str); 2] = [
    ("WEBKIT_FORCE_DMABUF_RENDERER", "1"),
    ("WEBKIT_DMABUF_RENDERER_FORCE_SHM", "1"),
];
const RENDERER_SWITCHES: [&str; 4] = [
    "WEBKIT_FORCE_DMABUF_RENDERER",
    "WEBKIT_DMABUF_RENDERER_FORCE_SHM",
    "WEBKIT_DISABLE_DMABUF_RENDERER",
    "WEBKIT_DISABLE_COMPOSITING_MODE",
];

/// What `select_backend` changed, with the values before.
static REPLACED: OnceLock<Vec<(&str, Option<OsString>)>> = OnceLock::new();

/// Other programs must start with these values.
pub fn replaced() -> &'static [(&'static str, Option<OsString>)] {
    REPLACED.get().map_or(&[], Vec::as_slice)
}

/// Call it before GTK starts. Fails with `Unsupported` without an X11 or XWayland display.
///
/// # Safety
/// No other thread may run, because this changes the environment of the process.
pub unsafe fn select_backend() -> Result<Session, WindowError> {
    let session = Session::read();
    let is_set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let overrides = overrides(is_set, Path::new(NVIDIA_DRIVER).exists())?;
    let before = |&(name, _): &(&'static str, _)| (name, std::env::var_os(name));
    REPLACED.get_or_init(|| overrides.iter().map(before).collect());
    for (name, value) in overrides {
        // SAFETY: the caller guarantees that no other thread runs.
        unsafe { std::env::set_var(name, value) };
    }
    Ok(session)
}

fn overrides(
    is_set: impl Fn(&str) -> bool,
    nvidia: bool,
) -> Result<Vec<(&'static str, &'static str)>, WindowError> {
    if !is_set("DISPLAY") {
        return Err(WindowError::Unsupported);
    }
    // The overlay works only on X11, also where the session prefers Wayland.
    let mut overrides = vec![("GDK_BACKEND", "x11")];
    if nvidia && !RENDERER_SWITCHES.into_iter().any(is_set) {
        overrides.extend(NVIDIA_RENDERER);
    }
    Ok(overrides)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(set: &[&str], nvidia: bool) -> Result<Vec<&'static str>, WindowError> {
        let overrides = overrides(|name| set.contains(&name), nvidia)?;
        Ok(overrides.into_iter().map(|(name, _)| name).collect())
    }

    #[test]
    fn keeps_the_renderer_that_the_user_chose() {
        let all = vec![
            "GDK_BACKEND",
            "WEBKIT_FORCE_DMABUF_RENDERER",
            "WEBKIT_DMABUF_RENDERER_FORCE_SHM",
        ];
        assert_eq!(names(&["DISPLAY"], true), Ok(all));
        assert_eq!(names(&["DISPLAY"], false), Ok(vec!["GDK_BACKEND"]));
        let chosen = ["DISPLAY", "GDK_BACKEND", "WEBKIT_DISABLE_DMABUF_RENDERER"];
        assert_eq!(names(&chosen, true), Ok(vec!["GDK_BACKEND"]));
        assert_eq!(
            names(&["WAYLAND_DISPLAY"], true),
            Err(WindowError::Unsupported)
        );
    }
}
