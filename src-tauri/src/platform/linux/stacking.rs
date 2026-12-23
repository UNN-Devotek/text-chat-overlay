use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gtk::glib;

use super::bus::Bus;
use super::hyprland::HyprlandPin;
use super::kwin::KwinStacking;
use super::reconciler::{RETRY_DELAYS, Reconciler, Step};
use super::session::{Desktop, Session};
use crate::platform::{AppliedState, OutputStacking, WindowError};

const CLEANUP_LIMIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackingTarget {
    /// From `X11Window::mapping`. None while the overlay is hidden.
    pub mapping: Option<u32>,
    /// The game runs on the output of the overlay. False if this is unknown.
    pub shared_output: bool,
}

/// The current map of the overlay, readable on the worker before the next target arrives.
#[derive(Clone, Default)]
pub struct LiveMapping(Arc<Mutex<Option<u32>>>);

impl LiveMapping {
    pub fn set(&self, mapping: Option<u32>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = mapping;
    }

    pub fn get(&self) -> Option<u32> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackingReport {
    Applied(AppliedState),
    Retrying(WindowError),
    /// Offer the manual rule of the desktop.
    GaveUp(WindowError),
}

/// None on a desktop with ordinary stacking only. Set a target at startup so that a rule left by
/// a crash is removed. `report` runs on the worker thread.
pub fn spawn_stacking(
    session: Session,
    live_mapping: LiveMapping,
    report: impl Fn(StackingReport) + Send + 'static,
) -> Result<Option<Reconciler<StackingTarget>>, WindowError> {
    match session.desktop {
        Desktop::KwinWayland => {
            let kwin = KwinStacking::new(Bus::session(), glib::user_config_dir(), live_mapping);
            Ok(Some(Reconciler::spawn(
                RETRY_DELAYS,
                move |step: Step<StackingTarget>| match step {
                    Step::Apply {
                        target,
                        last_attempt,
                    } => {
                        kwin.set_mapping(target.mapping);
                        let result = kwin.reconcile(target.shared_output);
                        send(&report, result, last_attempt)
                    }
                    Step::CleanUp => kwin.clean_up(CLEANUP_LIMIT).is_ok(),
                },
            )))
        }
        Desktop::Hyprland => {
            let pin = HyprlandPin::new().ok_or(WindowError::Unsupported)?;
            Ok(Some(Reconciler::spawn(
                RETRY_DELAYS,
                move |step: Step<StackingTarget>| match step {
                    Step::Apply {
                        target,
                        last_attempt,
                    } => {
                        let wanted = target.shared_output && target.mapping.is_some();
                        send(&report, pin.reconcile(wanted), last_attempt)
                    }
                    Step::CleanUp => pin.reconcile(false).is_ok(),
                },
            )))
        }
        Desktop::X11 | Desktop::OtherWayland | Desktop::Gamescope => Ok(None),
    }
}

fn send(
    report: &impl Fn(StackingReport),
    result: Result<AppliedState, WindowError>,
    last_attempt: bool,
) -> bool {
    report(match result {
        Ok(state) => StackingReport::Applied(state),
        Err(error) if last_attempt => StackingReport::GaveUp(error),
        Err(error) => StackingReport::Retrying(error),
    });
    result.is_ok()
}
