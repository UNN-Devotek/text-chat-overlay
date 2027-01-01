use std::time::Duration;

use tauri::{LogicalSize, PhysicalPosition, PhysicalSize, Webview};

use super::{App, Event, native};
use crate::{
    account, bridge, chat,
    desktop::{notifications::Notice, shortcuts},
    ids::Id,
    ipc::types::{Code, Gesture, GestureMode, UiAction},
    lifecycle::{self, Effect as Life},
    platform::{DetectionError, GameSample, InputGrab, OverlayWindow, Owner, Target, WindowError},
    session,
    window::{self, Effect, Status},
};

const POLL: Duration = Duration::from_millis(50);
/// The page reports the end of a captured gesture itself. A release without that report ends it later.
const RELEASE_LIMIT: Duration = Duration::from_millis(500);
/// Longer than each limit of the window reducer, which ends an activation first.
const ACTIVATION_LIMIT: Duration = Duration::from_secs(4);

/// What the coordinator remembers between native calls.
#[derive(Default)]
pub(super) struct Presentation {
    status: Status,
    page_ready: bool,
    pub(super) credentials_read: bool,
    started: bool,
    /// The mode of the gesture that the current command began.
    pub(super) begun: Option<GestureMode>,
    /// When a released button ends the captured gesture.
    gesture_until: Option<Duration>,
    activation: Option<Activation>,
    next_poll: Duration,
    elevated: bool,
    warned_input_grab: bool,
    game_origin: Option<(i32, i32)>,
}

#[derive(Clone, Copy)]
struct Activation {
    generation: Id,
    target: Target,
    until: Duration,
}

impl Presentation {
    pub(super) fn deadline(&self) -> Option<Duration> {
        (self.gesture_until.is_some() || self.activation.is_some()).then_some(self.next_poll)
    }
}

impl From<native::Event> for Event {
    fn from(event: native::Event) -> Self {
        Self::Surface(event)
    }
}

impl App {
    pub(super) fn lifecycle(&mut self, event: lifecycle::Event) {
        let before = (self.lifecycle.phase(), self.lifecycle.intent());
        let now = self.now();
        let effects = self.lifecycle.handle(now, event);
        let (phase, window) = (self.lifecycle.phase(), self.lifecycle.intent());
        if (phase, window) != before {
            log::info!(phase:?, window:?; "lifecycle changed");
        }
        for effect in effects {
            self.lifecycle_effect(effect);
        }
    }

    fn lifecycle_effect(&mut self, effect: Life) {
        match effect {
            Life::Window(event) => self.window(event),
            Life::SocketDemand(wanted) => self.session(session::Event::Demand(wanted)),
            Life::Shortcuts(scope) => self.set_shortcut_scope(scope),
            Life::GameChanged(running) => self.game_changed(running),
            Life::GameRequired => self.show_notice(Notice::GameRequired),
            Life::SetupComplete { running } => self.show_notice(Notice::Setup { running }),
            Life::Navigate(action) => self.navigate_by_key(action),
            Life::Recall(slot) => self.recall(slot),
            Life::SaveExpandedAndFlush => self.begin_closing(),
            Life::StopWorkers => self.stop_workers(),
            Life::ReleaseHooks => self.release_shortcuts(),
            Life::RestorePanelsAndPin => self.restore_desktop(),
            // `restore_desktop` covers the stacking, and `finish_closing` the rest.
            Life::RemoveStacking { .. } | Life::FlushDiagnostics | Life::DisposeTray => {}
        }
    }

    fn game_changed(&mut self, running: bool) {
        self.chat(chat::Event::Game(running));
        // Chat forgot the names of the last game.
        self.bridge_shared = Default::default();
        self.account(account::Event::GameChanged { running });
        self.bridge(match running {
            true => bridge::Event::Start,
            false => bridge::Event::Stop,
        });
        self.samplers.set_running(running);
        if !running {
            self.presentation.warned_input_grab = false;
            self.offer_cursor_repair();
        }
    }

    pub(super) fn sample_game(&mut self, sample: Result<GameSample, DetectionError>) {
        match &sample {
            Ok(sample) => {
                log::debug!(running = !sample.pids.is_empty(); "game sampled");
                self.game = sample.clone();
            }
            Err(error) => log::debug!(error:?; "game not sampled"),
        }
        self.lifecycle(lifecycle::Event::Game(sample));
        self.warn_input_grab();
        self.follow_game_window();
        self.check_tray();
        // The shell can minimize or restore the window without an event.
        self.confirm_status();
    }

    /// No event reports that the game moved to another monitor.
    fn follow_game_window(&mut self) {
        let origin = match self.lifecycle.running() {
            true => self.surface.game_origin(),
            false => None,
        };
        if self.presentation.game_origin != origin {
            self.presentation.game_origin = origin;
            self.window(window::Event::Probe);
        }
    }

    fn warn_input_grab(&mut self) {
        let grab: Option<InputGrab> = self.game.input_grab;
        if grab.is_some()
            && self.lifecycle.running()
            && self.stream.is_open()
            && !self.presentation.warned_input_grab
        {
            self.presentation.warned_input_grab = true;
            log::warn!("exclusive input grab detected");
            self.notice(Code::InputGrab);
        }
    }

    pub(super) fn sample_foreground(&mut self, sample: Result<Owner, WindowError>) {
        log::debug!(owner:? = sample; "foreground sampled");
        self.lifecycle(lifecycle::Event::Foreground(sample));
    }

    /// Shows nothing before the page and the first account state are ready.
    pub(super) fn start_presentation(&mut self) {
        let presentation = &self.presentation;
        if presentation.started || !presentation.page_ready || !presentation.credentials_read {
            return;
        }
        let lacks_credential = !self.account.has_credential();
        // Only the search for the game folder can still find the credential.
        if lacks_credential && !self.needs_setup() && !self.account.is_idle() {
            return;
        }
        self.presentation.started = true;
        // A player can finish the setup before the first account exists.
        let had_account = self.settings.settings().setup.active_account.is_some();
        let setup = self.needs_setup() || (lacks_credential && had_account);
        let tray = self.integration.has_tray();
        self.lifecycle(lifecycle::Event::Start { setup, tray });
    }

    pub(super) fn window(&mut self, event: window::Event) {
        let now = self.now();
        let effects = self.window.handle(now, event);
        if !self.window.has_active_gesture() {
            self.presentation.gesture_until = None;
        }
        self.present(effects);
    }

    pub(super) fn present(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            self.window_effect(effect);
        }
    }

    fn window_effect(&mut self, effect: Effect) {
        match effect {
            Effect::ShowPassive => requested(self.surface.overlay().show_passive()),
            Effect::Hide => requested(self.surface.overlay().hide()),
            Effect::Minimize => requested(self.surface.overlay().minimize()),
            Effect::Restore => requested(self.surface.overlay().restore()),
            Effect::ToggleMaximize => requested(self.surface.overlay().toggle_maximize()),
            Effect::Topmost(enabled) => {
                report(self.surface.overlay().set_topmost(enabled));
            }
            Effect::Focusable(enabled) => {
                report(self.surface.overlay().set_focusable(enabled));
            }
            Effect::Activate { target, generation } => self.activate(target, generation),
            Effect::ActivationFailed(target, _) => {
                self.presentation.activation = None;
                log::info!("activation refused");
                if target == Target::Overlay {
                    self.notice(Code::FocusDenied);
                }
            }
            Effect::FocusWebview => {
                let webview: &Webview = self.surface.window.as_ref();
                if webview.set_focus().is_err() {
                    log::warn!("webview focus failed");
                }
            }
            Effect::FocusComposer => self.act(UiAction::Focus),
            Effect::Blur => self.act(UiAction::Blur),
            Effect::Wake => self.act(UiAction::Wake),
            Effect::Remeasure => self.act(UiAction::Remeasure),
            Effect::Apply {
                generation,
                surface,
            } => {
                let applied = self.surface.overlay().apply(surface);
                super::post(Event::Window(window::Event::Applied {
                    generation,
                    success: applied.is_ok(),
                }));
                report(applied);
            }
            Effect::Ready => {
                log::info!("page ready");
                self.presentation.page_ready = true;
                self.start_presentation();
            }
            Effect::Context(context) => self.lifecycle(lifecycle::Event::Context(context)),
            Effect::Limits { min, max } => {
                let size = |(width, height)| LogicalSize::new(width, height);
                report(self.surface.arrange(|window| {
                    window.set_min_size(Some(size(min)))?;
                    window.set_max_size(max.map(size))
                }));
            }
            Effect::Place(rect) => {
                report(self.surface.unsnap());
                report(self.surface.arrange(|window| {
                    if window.is_maximized()? {
                        window.unmaximize()?;
                    }
                    // A move to a monitor with another scale resizes the window, so the size comes last.
                    window.set_position(PhysicalPosition::new(rect.x, rect.y))?;
                    window.set_size(PhysicalSize::new(rect.width, rect.height))
                }));
            }
            Effect::Begin(mode) => self.begin_gesture(mode),
            Effect::Track => self.track_pointer(),
            Effect::Reload => {
                log::info!("page loading");
                report(self.surface.load_page());
            }
            Effect::Unload => {
                log::info!("page unloaded");
                self.shortcuts(shortcuts::Event::PageExited);
                self.stream.detach();
                report(self.surface.unload_page());
            }
            Effect::Persist(bounds) => {
                self.store_bounds(bounds);
            }
            Effect::Observe => super::post(native::Event::Moved.into()),
            Effect::Readback(generation) => {
                let placement = self.surface.placement();
                let rect = placement.and_then(|(rect, temporary)| (!temporary).then_some(rect));
                super::post(Event::Window(window::Event::Readback { generation, rect }));
            }
            Effect::SizeResult(bounds) => {
                if let Some(reply) = self.waiting.sizes.pop_front() {
                    reply.send(bounds.map(Some).ok_or(Code::Native.into()));
                }
            }
            Effect::Probe(generation) => {
                let game_origin = self.surface.game_origin();
                super::post(Event::Window(window::Event::Output {
                    generation,
                    game_origin,
                }));
            }
            Effect::SharedOutput(shared) => {
                self.lifecycle(lifecycle::Event::SharedOutput(shared));
            }
            Effect::Reconcile(elevated) => self.presentation.elevated = elevated,
        }
    }

    fn activate(&mut self, target: Target, generation: Id) {
        let requested = self.surface.overlay().activate(target);
        let now = self.now().mono;
        self.presentation.activation = Some(Activation {
            generation,
            target,
            until: now + ACTIVATION_LIMIT,
        });
        self.presentation.next_poll = now + POLL;
        match requested {
            Ok(()) => self.sample_activation(),
            Err(error) => self.report_activation(generation, Err(error)),
        }
    }

    pub(super) fn poll_presentation(&mut self) {
        let now = self.now().mono;
        self.presentation.next_poll = now + POLL;
        if let Some(activation) = self.presentation.activation {
            if now < activation.until {
                self.sample_activation();
            } else {
                self.presentation.activation = None;
            }
        }
        if let Some(until) = &mut self.presentation.gesture_until {
            if !self.surface.has_released_gesture() {
                *until = now + RELEASE_LIMIT;
            } else if *until <= now {
                self.end_gesture();
            }
        }
    }

    fn sample_activation(&mut self) {
        let Some(activation) = self.presentation.activation else {
            return;
        };
        let sample = self.surface.foreground();
        let wanted = match activation.target {
            Target::Overlay => Owner::Overlay,
            Target::Game => Owner::Game,
        };
        if sample == Ok(wanted) {
            self.presentation.activation = None;
        }
        self.report_activation(activation.generation, sample);
    }

    fn report_activation(&self, generation: Id, result: Result<Owner, WindowError>) {
        super::post(Event::Window(window::Event::Activation {
            generation,
            result,
        }));
    }

    fn begin_gesture(&mut self, mode: GestureMode) {
        self.presentation.begun = Some(mode);
        if mode == GestureMode::Captured {
            let now = self.now().mono;
            self.presentation.gesture_until = Some(now + RELEASE_LIMIT);
            self.presentation.next_poll = now + POLL;
            return;
        }
        // Windows starts no move for a released button, and Tao then refuses every later one.
        if self.surface.has_released_gesture() {
            self.window(window::Event::Gesture(Gesture::End));
            return;
        }
        let started = self.surface.window.start_dragging();
        if started.is_err() {
            self.presentation.begun = None;
            self.window(window::Event::Gesture(Gesture::Cancel));
        }
        report(started);
    }

    /// WebKitGTK reports wrong screen positions while the window moves, so the page sends none.
    fn track_pointer(&mut self) {
        match self.surface.window.cursor_position() {
            Ok(PhysicalPosition { x, y }) => self.window(window::Event::Dragged { x, y }),
            Err(_) => report(Err(WindowError::NotFound)),
        }
    }

    fn end_gesture(&mut self) {
        self.presentation.gesture_until = None;
        self.observe_placement();
        self.window(window::Event::Gesture(Gesture::End));
    }

    fn observe_placement(&mut self) {
        // An unmapped X11 window has no real bounds.
        if !self.presentation.status.visible {
            return;
        }
        if let Some((rect, maximized_or_snapped)) = self.surface.placement() {
            self.window(window::Event::Observed {
                rect,
                maximized_or_snapped,
            });
        }
    }

    pub(super) fn surface(&mut self, event: native::Event) {
        match event {
            native::Event::Status => self.confirm_status(),
            native::Event::Dismissed => {
                self.set_status(Status::default());
                self.confirm_status();
            }
            native::Event::Moved => self.observe_placement(),
            native::Event::GestureEnded => self.end_gesture(),
            native::Event::Displays => {
                let monitors = self.surface.monitors();
                self.window(window::Event::Monitors(monitors));
            }
            native::Event::StackingFailed => self.show_notice(Notice::Stacking),
            native::Event::RegionEntered => self.lifecycle(lifecycle::Event::Activity),
            native::Event::RendererExited
                if self.window.is_unloaded() || self.closing.is_some() => {}
            native::Event::RendererExited => {
                log::error!("webview_failure");
                self.shortcuts(shortcuts::Event::PageExited);
                self.stream.detach();
                self.window(window::Event::RendererExited);
            }
            native::Event::BrowserExited => {
                log::error!("webview_failure");
                self.lifecycle(lifecycle::Event::Quit);
            }
        }
    }

    fn confirm_status(&mut self) {
        let window = &self.surface.window;
        self.set_status(Status {
            visible: window.is_visible().unwrap_or(false),
            focused: self.surface.is_focused(),
            minimized: window.is_minimized().unwrap_or(false),
        });
    }

    fn set_status(&mut self, status: Status) {
        if self.presentation.status != status {
            self.presentation.status = status;
            self.window(window::Event::Confirm(status));
            self.lifecycle(lifecycle::Event::Window(status));
        }
    }

    /// Follows the window, the game and the settings. Does nothing without a change.
    pub(super) fn update_desktop(&mut self) {
        let status = self.presentation.status;
        let hides_panels = self.settings.settings().desktop.kde_panel_hide_in_game
            && self.lifecycle.running()
            && status.visible
            && !status.minimized;
        if let Some(desktop) = &mut self.desktop {
            desktop.update(&self.surface, self.presentation.elevated, hides_panels);
        }
    }
}

/// No event reports the end of each such change.
fn requested(result: Result<(), WindowError>) {
    report(result);
    super::post(native::Event::Status.into());
}

fn report<E>(result: Result<(), E>) {
    if result.is_err() {
        log::warn!("window change failed");
    }
}
