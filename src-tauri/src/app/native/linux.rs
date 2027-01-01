use std::{io, path::PathBuf, sync::Once, time::Duration};

use gtk::gdk;
use tauri::{Url, WebviewWindow};
use tokio::signal::unix::{SignalKind, signal};
use webkit2gtk::WebViewExt;

pub(in crate::app) use crate::platform::linux::{
    session::Session,
    update::{replace_other_build, watch_program},
};
use crate::{
    app::Poster,
    platform::{
        ForegroundSampler, GameDetector, OverlayWindow, Owner, PhysicalRect, WindowError,
        linux::{
            backend::select_backend,
            detector::ProcfsDetector,
            foreground::HelperSampler,
            panels::spawn_panels,
            reconciler::Reconciler,
            stacking::{StackingReport, StackingTarget, spawn_stacking},
            webview,
            window::X11Window,
        },
    },
    window::{Host, Monitor},
};

pub(in crate::app) const HOST: Host = Host::Linux;
pub(in crate::app) const FOREGROUND_INTERVAL: Duration = Duration::from_millis(300);
pub(in crate::app) const MISSING_WEBVIEW: &str = "WebKitGTK 4.1 is not installed.";
/// A reload does nothing for a page that ended before it was there.
const PAGE: &str = "tauri://localhost/";
const STACKING_LIMIT: Duration = Duration::from_secs(5);
const PANELS_LIMIT: Duration = Duration::from_secs(6);

pub(in crate::app) fn select_session() -> Result<Session, WindowError> {
    // SAFETY: `run` calls this first, before any thread starts.
    unsafe { select_backend() }
}

pub(in crate::app) fn show_failure(message: String) {
    eprintln!("{message}");
}

/// Returns when the session or the user asks the process to end.
pub(in crate::app) async fn terminated() -> io::Result<()> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut hangup = signal(SignalKind::hangup())?;
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
        _ = hangup.recv() => {}
    }
    Ok(())
}

pub(in crate::app) fn detector() -> impl GameDetector {
    ProcfsDetector::new("/proc")
}

pub(in crate::app) fn foreground_sampler(session: Session) -> Option<impl ForegroundSampler> {
    let sampler = HelperSampler::new(session);
    if sampler.is_none() {
        log::warn!("active window unknown: kdotool, xdotool or hyprctl is not installed");
    }
    sampler
}

pub(in crate::app) struct Surface {
    pub(in crate::app) window: WebviewWindow,
    overlay: X11Window,
}

impl Surface {
    pub(in crate::app) fn new(
        window: WebviewWindow,
        session: Session,
        poster: &Poster,
    ) -> Result<Self, WindowError> {
        let gone = |_| WindowError::NotFound;
        let overlay = X11Window::new(window.gtk_window().map_err(gone)?, session)?;
        let composited = overlay.is_composited();
        if let Some(screen) = gdk::Screen::default() {
            let poster = poster.clone();
            screen.connect_monitors_changed(move |_| poster.post(super::Event::Displays.into()));
        }
        let poster = poster.clone();
        window
            .with_webview(move |webview| {
                webview::configure(&webview.inner(), composited, session.wayland, move || {
                    poster.post(super::Event::RendererExited.into());
                });
            })
            .map_err(gone)?;
        Ok(Self { window, overlay })
    }

    pub(in crate::app) fn arrange(
        &self,
        change: impl FnOnce(&WebviewWindow) -> tauri::Result<()>,
    ) -> Result<(), WindowError> {
        change(&self.window).map_err(|_| WindowError::NotFound)
    }

    /// The desktop ends a tiled state with the next placement.
    pub(in crate::app) fn unsnap(&self) -> Result<(), WindowError> {
        Ok(())
    }

    pub(in crate::app) fn load_page(&self) -> tauri::Result<()> {
        let page = Url::parse(PAGE).map_err(io::Error::other)?;
        self.window.navigate(page)
    }

    pub(in crate::app) fn unload_page(&self) -> tauri::Result<()> {
        self.window
            .with_webview(|webview| WebViewExt::terminate_web_process(&webview.inner()))
    }

    /// The regular exit of the render process can crash in the NVIDIA driver.
    pub(in crate::app) fn end_page(&self) -> tauri::Result<()> {
        self.unload_page()
    }

    pub(in crate::app) fn overlay(&self) -> &impl OverlayWindow {
        &self.overlay
    }

    pub(in crate::app) fn is_focused(&self) -> bool {
        self.overlay.has_input_focus().unwrap_or(false)
    }

    pub(in crate::app) fn foreground(&mut self) -> Result<Owner, WindowError> {
        self.overlay.foreground()
    }

    /// The rectangle, and whether the window is maximized.
    pub(in crate::app) fn placement(&self) -> Option<(PhysicalRect, bool)> {
        let position = self.window.outer_position().ok()?;
        let size = self.window.outer_size().ok()?;
        let rect = PhysicalRect {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        };
        Some((rect, self.window.is_maximized().unwrap_or(false)))
    }

    /// The primary monitor comes first.
    pub(in crate::app) fn monitors(&self) -> Vec<Monitor> {
        let primary = self.window.primary_monitor().ok().flatten();
        let primary = primary.map(|monitor| *monitor.position());
        let mut monitors = self.window.available_monitors().unwrap_or_default();
        monitors.sort_by_key(|monitor| Some(*monitor.position()) != primary);
        monitors.iter().map(monitor).collect()
    }

    pub(in crate::app) fn game_origin(&self) -> Option<(i32, i32)> {
        let rect = self.overlay.game_rect().ok()?;
        Some((rect.x, rect.y))
    }

    pub(in crate::app) fn has_released_gesture(&self) -> bool {
        !self.overlay.has_pressed_button()
    }

    /// The number of the current map. A window rule of the desktop applies to one map.
    pub(in crate::app) fn mapping(&self) -> Option<u32> {
        self.overlay.mapping()
    }
}

fn monitor(monitor: &tauri::Monitor) -> Monitor {
    let (position, size) = (monitor.position(), monitor.size());
    let work = monitor.work_area();
    Monitor {
        physical: PhysicalRect {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        },
        work: PhysicalRect {
            x: work.position.x,
            y: work.position.y,
            width: work.size.width,
            height: work.size.height,
        },
        logical_origin: (position.x, position.y),
        scale: monitor.scale_factor(),
    }
}

/// Desktop settings that the overlay changes while the game runs.
pub(in crate::app) struct Desktop {
    stacking: Option<Reconciler<StackingTarget>>,
    target: StackingTarget,
    panels: Option<Reconciler<bool>>,
    hides_panels: bool,
}

impl Desktop {
    /// Also removes what a crash left behind.
    pub(in crate::app) fn new(
        session: Session,
        surface: &Surface,
        record: PathBuf,
        poster: &Poster,
    ) -> Self {
        let target = StackingTarget {
            mapping: None,
            shared_output: false,
        };
        let (poster, once) = (poster.clone(), Once::new());
        let stacking = spawn_stacking(session, surface.overlay.live_mapping(), move |report| {
            if matches!(report, StackingReport::GaveUp(_)) {
                log::warn!("stacking above the game unavailable");
                once.call_once(|| poster.post(super::Event::StackingFailed.into()));
            }
        });
        let stacking = stacking.unwrap_or_else(|_| {
            log::warn!("desktop stacking service unavailable");
            None
        });
        if let Some(stacking) = &stacking {
            stacking.set(target);
        }
        let panels = session.plasma.then(|| {
            spawn_panels(record, |result| {
                if result.is_err() {
                    log::warn!("panel change failed");
                }
            })
        });
        if let Some(panels) = &panels {
            panels.set(false);
        }
        Self {
            stacking,
            target,
            panels,
            hides_panels: false,
        }
    }

    pub(in crate::app) fn update(&mut self, surface: &Surface, elevated: bool, hides_panels: bool) {
        let target = StackingTarget {
            mapping: surface.mapping(),
            shared_output: elevated,
        };
        if self.target != target {
            self.target = target;
            if let Some(stacking) = &self.stacking {
                stacking.set(target);
            }
        }
        if self.hides_panels != hides_panels {
            self.hides_panels = hides_panels;
            if let Some(panels) = &self.panels {
                panels.set(hides_panels);
            }
        }
    }

    /// Waits within the desktop cleanup budgets and logs a failed restoration.
    pub(in crate::app) fn restore(self) {
        let panels = self.panels.is_none_or(|panels| panels.stop(PANELS_LIMIT));
        let stacking = self
            .stacking
            .is_none_or(|stacking| stacking.stop(STACKING_LIMIT));
        if !panels || !stacking {
            log::warn!("desktop restoration incomplete");
        }
    }
}
