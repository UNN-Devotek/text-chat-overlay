use std::{cell::RefCell, path::PathBuf, time::Duration};

use tauri::{Url, WebviewWindow};
use windows::{
    Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONERROR, MB_OK, MB_YESNO, MessageBoxW},
    core::{HSTRING, w},
};

pub(in crate::app) use crate::platform::windows::replace_other_build;
use crate::{
    app::Poster,
    config,
    desktop::opener::Destination,
    platform::{
        ForegroundSampler, GameDetector, OverlayWindow, Owner, PhysicalRect, WindowError,
        windows::{
            OverlayEvent, ShowState, WindowsForeground, WindowsGameDetector, WindowsOverlay,
            spare_memory,
        },
    },
    window::{Host, Monitor},
};

pub(in crate::app) const HOST: Host = Host::Windows;
pub(in crate::app) const FOREGROUND_INTERVAL: Duration = Duration::from_millis(100);

pub(in crate::app) const MISSING_WEBVIEW: &str = "Microsoft Edge WebView2 is not installed. \
    Get the Evergreen Runtime at https://developer.microsoft.com/microsoft-edge/webview2";
const WEBVIEW_PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2";
/// For scripts that start the portable edition.
const NO_DIALOG: &str = "TCO_PORTABLE_NO_DIALOG";

/// Windows needs no facts about the desktop session.
#[derive(Clone, Copy)]
pub(in crate::app) struct Session;

pub(in crate::app) fn select_session() -> Result<Session, WindowError> {
    Ok(Session)
}

pub(in crate::app) fn show_failure(message: String) {
    eprintln!("{message}");
    if config::PORTABLE && std::env::var_os(NO_DIALOG).is_some_and(|value| value == "1") {
        return;
    }
    let (text, buttons) = if message == MISSING_WEBVIEW {
        (format!("{message}\n\nOpen this page now?"), MB_YESNO)
    } else {
        (message, MB_OK)
    };
    let title = w!("Text Chat Overlay");
    // SAFETY: both strings live until the dialog closes, and the dialog has no owner window.
    let answer = unsafe { MessageBoxW(None, &HSTRING::from(text), title, buttons | MB_ICONERROR) };
    if answer == IDYES
        && Destination::new(WEBVIEW_PAGE)
            .and_then(Destination::open)
            .is_err()
    {
        eprintln!("The page did not open.");
    }
}

pub(in crate::app) fn detector() -> impl GameDetector {
    WindowsGameDetector
}

pub(in crate::app) fn foreground_sampler(_: Session) -> Option<impl ForegroundSampler> {
    Some(WindowsForeground::default())
}

pub(in crate::app) struct Surface {
    pub(in crate::app) window: WebviewWindow,
    overlay: WindowsOverlay,
    foreground: WindowsForeground,
    /// The address of the page while it is unloaded.
    unloaded: RefCell<Option<Url>>,
}

impl Surface {
    pub(in crate::app) fn new(
        window: WebviewWindow,
        _: Session,
        _: &Poster,
    ) -> Result<Self, WindowError> {
        let overlay = WindowsOverlay::attach(window.clone(), |event| {
            use super::Event;
            crate::app::post(
                match event {
                    OverlayEvent::Presented(false) => Event::Dismissed,
                    OverlayEvent::Presented(true) | OverlayEvent::Activated(_) => Event::Status,
                    OverlayEvent::GestureStarted => return,
                    OverlayEvent::GestureEnded => Event::GestureEnded,
                    OverlayEvent::DisplaysChanged => Event::Displays,
                    OverlayEvent::RegionEntered => Event::RegionEntered,
                    OverlayEvent::RendererExited => Event::RendererExited,
                    OverlayEvent::BrowserExited => Event::BrowserExited,
                }
                .into(),
            );
        })?;
        Ok(Self {
            window,
            overlay,
            foreground: WindowsForeground::default(),
            unloaded: RefCell::default(),
        })
    }

    pub(in crate::app) fn arrange(
        &self,
        change: impl FnOnce(&WebviewWindow) -> tauri::Result<()>,
    ) -> Result<(), WindowError> {
        self.overlay.change(change)
    }

    pub(in crate::app) fn load_page(&self) -> tauri::Result<()> {
        let Some(page) = self.unloaded.take() else {
            return self.window.reload();
        };
        spare_memory(&self.window, false)?;
        self.window.navigate(page)
    }

    /// WebView2 cannot end the process of a page, so an empty page replaces it.
    pub(in crate::app) fn unload_page(&self) -> tauri::Result<()> {
        let page = self.window.url()?;
        let empty = Url::parse("about:blank").map_err(std::io::Error::other)?;
        self.window.navigate(empty)?;
        self.unloaded.replace(Some(page));
        spare_memory(&self.window, true)
    }

    pub(in crate::app) fn overlay(&self) -> &impl OverlayWindow {
        &self.overlay
    }

    pub(in crate::app) fn is_focused(&self) -> bool {
        self.overlay.is_focused()
    }

    pub(in crate::app) fn foreground(&mut self) -> Result<Owner, WindowError> {
        self.foreground.sample()
    }

    /// The rectangle, and whether the window is maximized or snapped.
    pub(in crate::app) fn placement(&self) -> Option<(PhysicalRect, bool)> {
        let placement = self.overlay.placement().ok()?;
        match placement.state {
            ShowState::Minimized => None,
            state => Some((placement.bounds, state != ShowState::Normal)),
        }
    }

    /// The primary monitor comes first.
    pub(in crate::app) fn monitors(&self) -> Vec<Monitor> {
        let mut displays = self.overlay.displays().unwrap_or_default();
        displays.sort_by_key(|display| !display.primary);
        displays
            .iter()
            .map(|display| Monitor {
                physical: display.bounds,
                work: display.work_area,
                logical_origin: (display.bounds.x, display.bounds.y),
                scale: display.scale,
            })
            .collect()
    }

    /// Windows stacks the overlay above the game on every monitor.
    pub(in crate::app) fn game_origin(&self) -> Option<(i32, i32)> {
        None
    }

    pub(in crate::app) fn has_released_gesture(&self) -> bool {
        !self.overlay.has_pressed_button()
    }
}

/// Windows needs no change of the desktop.
pub(in crate::app) struct Desktop;

impl Desktop {
    pub(in crate::app) fn new(_: Session, _: &Surface, _: PathBuf, _: &Poster) -> Self {
        Self
    }

    pub(in crate::app) fn update(&mut self, _: &Surface, _: bool, _: bool) {}

    pub(in crate::app) fn restore(self) {}
}
