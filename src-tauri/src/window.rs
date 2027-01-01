use crate::{
    ids::{Id, Now},
    ipc::types::{self, Edge, Gesture, GestureMode, Measurement, Panel, PointerMode, WindowMode},
    platform::{InputSurface, Owner, PhysicalRect, Target, WindowError},
    settings::model::{Bounds, WindowPrefs},
};
use std::time::Duration;

mod activation;
mod geometry;
mod input;
mod placement;
#[cfg(test)]
#[path = "../../tests/overlay/window/tests.rs"]
mod tests;
mod transition;
pub use geometry::Monitor;

mod events;
pub use events::{Effect, Event, Host, Show, Status};

/// How long the window system may report steps of a placement.
const SETTLE: Duration = Duration::from_millis(500);
/// A page that keeps crashing loads again only after this time.
const RELOAD_PAUSE: Duration = Duration::from_secs(5);

/// How long a page may take to report its layout. Each further attempt doubles it up to the maximum.
const PAGE_LIMIT: Duration = Duration::from_secs(20);
const MAX_PAGE_LIMIT: Duration = Duration::from_secs(80);
/// How long the page stays loaded in a hidden window without a game.
const UNLOAD_PAUSE: Duration = Duration::from_secs(60);

struct PendingSize {
    id: Id,
    at: Option<Duration>,
    target: Bounds,
}
struct Activation {
    id: Id,
    target: Target,
    composer: bool,
    until: Duration,
}
struct Drag {
    edge: Edge,
    mode: GestureMode,
    origin: Bounds,
    start: Bounds,
    monitor: Monitor,
    placed: bool,
    /// The physical pointer position at the start.
    pointer: Option<(f64, f64)>,
}

pub struct Window {
    host: Host,
    monitors: Vec<Monitor>,
    monitor: Monitor,
    bounds: Bounds,
    observed: Option<PhysicalRect>,
    settling: Option<(PhysicalRect, Duration)>,
    saved: Bounds,
    /// The ordinary bounds while the present displays cannot hold them. The monitor of bounds
    /// from the settings is unknown.
    home: Option<(Bounds, Option<Monitor>)>,
    temporary: bool,
    status: Status,
    running: bool,
    game_owns_pointer: bool,
    mode: WindowMode,
    panel: Panel,
    pointer: PointerMode,
    generation: Id,
    collapse: Id,
    serial: u64,
    probe: Id,
    shared: Option<bool>,
    stacking_requested: bool,
    guard: Option<Duration>,
    activation: Option<Activation>,
    blur: Option<Duration>,
    ready: bool,
    context: types::InputContext,
    regions: Option<Vec<PhysicalRect>>,
    applied: Option<InputSurface>,
    pending: Option<(Id, InputSurface)>,
    focusable: bool,
    drag: Option<Drag>,
    size: Option<PendingSize>,
    save: Option<Duration>,
    strip: u32,
    /// Of the page, in its own pixels. A text scale of the desktop makes them larger.
    page_width: Option<f64>,
    repair: Option<Duration>,
    transition_at: Duration,
    /// When the page loads again unless it is ready.
    reload: Option<Duration>,
    page_limit: Duration,
    reloaded: Option<Duration>,
    unload: Option<Duration>,
    unloaded: bool,
    /// The page before a load or an unload can still answer until the new one subscribes.
    outdated: bool,
    shutdown: bool,
}
impl Window {
    /// Supply the primary monitor first, with work areas in physical desktop coordinates.
    pub fn new(host: Host, monitors: Vec<Monitor>, bounds: Bounds) -> Option<Self> {
        if monitors.is_empty() || !monitors.iter().all(Monitor::valid) {
            return None;
        }
        let monitor = match (bounds.x, bounds.y) {
            (Some(x), Some(y)) => geometry::nearest(&monitors, x, y, false),
            _ => monitors[0],
        };
        let wanted = bounds;
        let bounds = monitor.fit(wanted, 280);
        Some(Self {
            host,
            monitors,
            monitor,
            bounds,
            observed: None,
            settling: None,
            saved: bounds,
            home: (wanted.x.is_some() && wanted != bounds).then_some((wanted, None)),
            temporary: false,
            status: Status::default(),
            running: false,
            game_owns_pointer: false,
            mode: WindowMode::Expanded,
            panel: Panel::None,
            pointer: PointerMode::Normal,
            generation: Id(0),
            collapse: Id(0),
            serial: 0,
            probe: Id(0),
            shared: None,
            stacking_requested: false,
            guard: None,
            activation: None,
            blur: None,
            ready: false,
            context: types::InputContext::Normal,
            regions: None,
            applied: None,
            pending: None,
            focusable: true,
            drag: None,
            size: None,
            save: None,
            strip: 1,
            page_width: None,
            repair: None,
            transition_at: Duration::ZERO,
            reload: None,
            page_limit: PAGE_LIMIT * 2,
            reloaded: None,
            unload: None,
            unloaded: false,
            outdated: false,
            shutdown: false,
        })
    }
    fn id(&mut self) -> Id {
        self.serial += 1;
        Id(self.serial)
    }
    pub fn placement(&self) -> PhysicalRect {
        self.monitor.physical_bounds(self.bounds)
    }
    fn client(&self) -> PhysicalRect {
        self.observed.unwrap_or_else(|| self.placement())
    }
    #[cfg(feature = "desktop")]
    pub(crate) fn has_active_gesture(&self) -> bool {
        self.drag.is_some()
    }
    /// The ordinary bounds on the present displays.
    pub fn current_bounds(&self) -> Bounds {
        self.saved
    }
    /// The ordinary bounds to keep, also while their display is absent.
    pub fn expanded_bounds(&self) -> Bounds {
        self.home.map_or(self.saved, |(bounds, _)| bounds)
    }
    pub fn pointer_mode(&self) -> PointerMode {
        self.pointer
    }
    pub fn projection(&self, tray: bool, start_with_system: Option<bool>) -> types::Window {
        types::Window {
            running: self.running,
            visible: self.status.visible,
            focused: self.status.focused,
            mode: self.mode,
            pointer: self.pointer,
            panel: self.panel,
            generation: self.generation,
            collapse_generation: self.collapse,
            tray,
            start_with_system,
            bounds: self.saved,
        }
    }
    /// Call when the page begins to load.
    pub fn start(&mut self, now: Now) -> Vec<Effect> {
        self.reload = Some(now.mono + PAGE_LIMIT);
        let mut effects = Vec::new();
        self.limits(&mut effects);
        effects.push(Effect::Place(self.placement()));
        effects
    }
    pub fn next_deadline(&self) -> Option<Duration> {
        if self.shutdown {
            return None;
        }
        [
            self.guard,
            self.blur,
            self.activation.as_ref().map(|a| a.until),
            self.repair,
            self.settling.map(|(_, until)| until),
            self.save,
            self.reload,
            self.unload,
            self.size.as_ref().and_then(|s| s.at),
        ]
        .into_iter()
        .flatten()
        .min()
    }
    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        if self.shutdown {
            return vec![];
        }
        let mut effects = self.reduce(now.mono, event);
        self.plan_page(now.mono, &mut effects);
        let placed = effects.iter().rev().find_map(|effect| match effect {
            Effect::Place(rect) => Some(*rect),
            _ => None,
        });
        if let Some(rect) = placed
            && self.size.is_none()
        {
            self.settling = Some((rect, now.mono + SETTLE));
        }
        effects
    }
    fn reduce(&mut self, now: Duration, event: Event) -> Vec<Effect> {
        use Event::*;
        let mut out = vec![];
        let e = &mut out;
        match event {
            Running(on) => {
                self.running = on;
                if on {
                    self.expand(now, true, e)
                } else {
                    self.cancel();
                    self.game_owns_pointer = false
                }
                self.refresh_output(e)
            }
            GameForeground(on) => self.game_owns_pointer = on,
            Show(kind) => {
                self.show(now, kind, e);
                return out;
            }
            Hide { explicit } => {
                self.end_gesture(now, e);
                if explicit {
                    self.return_game(now, e)
                } else {
                    self.cancel()
                }
                e.push(Effect::Hide);
            }
            Minimize => {
                self.end_gesture(now, e);
                self.cancel();
                e.push(Effect::Minimize)
            }
            ToggleMaximize => {
                self.expand(now, true, e);
                e.push(Effect::ToggleMaximize)
            }
            ReturnFocus => self.return_game(now, e),
            Confirm(status) => self.confirm(now, status, e),
            Activation { generation, result } => self.verify(now, generation, result, e),
            Panel(panel) => self.panel(now, panel, e),
            Pointer(mode) => self.pointer(now, mode, e),
            ToggleManual => self.pointer(
                now,
                if self.pointer == PointerMode::Manual {
                    PointerMode::Normal
                } else {
                    PointerMode::Manual
                },
                e,
            ),
            Subscribed => {
                self.outdated = self.unloaded;
                return out;
            }
            Layout(_) if self.outdated => {}
            Layout(layout) => self.layout(layout, e),
            Applied {
                generation,
                success,
            } => {
                if self
                    .pending
                    .as_ref()
                    .is_some_and(|(id, _)| *id == generation)
                {
                    self.applied = self
                        .pending
                        .take()
                        .filter(|_| success)
                        .map(|(_, surface)| surface);
                }
                return out;
            }
            Gesture(g) => self.gesture(now, g, e),
            Dragged { x, y } => self.drag_to(x, y, e),
            Preset(b) => self.preset(now, b, e),
            Reset => self.preset(now, self.monitor.center(WindowPrefs::default().bounds), e),
            Size { width, height } => self.size(now, width, height, e),
            Observed {
                rect,
                maximized_or_snapped,
            } => self.observe(now, rect, maximized_or_snapped, e),
            Readback { generation, rect } => self.readback(generation, rect, e),
            Monitors(ms) if !ms.is_empty() && ms.iter().all(Monitor::valid) => {
                self.displays(now, ms, e)
            }
            Monitors(_) => {}
            Probe => self.refresh_output(e),
            Output {
                generation,
                game_origin,
            } if self.running && self.probe == generation && generation != Id(0) => {
                self.probe = Id(0);
                let shared =
                    game_origin.and_then(|p| geometry::shared(&self.monitors, p, self.client()));
                self.set_shared(shared, e)
            }
            Output { .. } => {}
            Collapse(height) => self.collapse(now, height, e),
            Settled(id) => self.settle(now, id, e),
            Expand => self.expand(now, false, e),
            Wake => {
                if self.mode == WindowMode::Expanded {
                    e.push(Effect::Wake)
                } else {
                    self.expand(now, true, e)
                }
            }
            RendererExited => {
                self.page_gone(now, e);
                let last = self.reloaded.map_or(now, |last| last + RELOAD_PAUSE);
                self.reload = Some(last.max(now));
                self.reload(now, e);
            }
            Deadline => self.deadline(now, e),
            Shutdown => {
                self.shutdown = true;
                self.cancel();
                self.end_gesture(now, e);
                self.size = None;
                return out;
            }
        }
        self.input(self.status.visible && !self.status.minimized, e);
        out
    }
    fn page_gone(&mut self, now: Duration, e: &mut Vec<Effect>) {
        self.cancel();
        self.ready = false;
        self.context(types::InputContext::Normal, e);
        self.end_gesture(now, e);
        self.cancel_size(e);
        self.expand(now, true, e);
        self.limits(e);
        self.applied = None;
        self.pending = None;
        self.invalidate(e);
    }
    pub fn is_unloaded(&self) -> bool {
        self.unloaded
    }
    fn plan_page(&mut self, now: Duration, e: &mut Vec<Effect>) {
        let used = self.running || self.status.visible;
        if used && std::mem::take(&mut self.unloaded) {
            self.load(now, e)
        }
        let unused = self.ready && !used;
        self.unload = unused.then(|| self.unload.unwrap_or(now + UNLOAD_PAUSE));
    }
    fn deadline(&mut self, now: Duration, e: &mut Vec<Effect>) {
        if self.unload.is_some_and(|t| t <= now) {
            self.page_gone(now, e);
            self.unloaded = true;
            self.outdated = true;
            e.push(Effect::Unload)
        }
        if self.guard.is_some_and(|t| t <= now) {
            self.guard = None
        }
        if self.blur.is_some_and(|t| t <= now) {
            self.blur = None;
            e.push(Effect::Blur)
        }
        if let Some(a) = &self.activation
            && now >= a.until
        {
            self.verify(now, a.id, Err(WindowError::TimedOut), e)
        }
        if let Some(s) = &mut self.size
            && s.at.is_some_and(|t| t <= now)
        {
            s.at = None;
            e.push(Effect::Readback(s.id))
        }
        if self.settling.is_some_and(|(_, until)| until <= now) {
            self.settling = None;
            e.push(Effect::Observe)
        }
        if self.save.is_some_and(|t| t <= now) {
            self.save = None;
            e.push(Effect::Persist(self.saved))
        }
        self.reload(now, e);
        self.repair(now, e)
    }
    fn reload(&mut self, now: Duration, e: &mut Vec<Effect>) {
        if self.reload.is_some_and(|t| t <= now) {
            self.load(now, e)
        }
    }
    fn load(&mut self, now: Duration, e: &mut Vec<Effect>) {
        self.reload = Some(now + self.page_limit);
        self.page_limit = MAX_PAGE_LIMIT.min(self.page_limit * 2);
        self.reloaded = Some(now);
        self.outdated = true;
        e.push(Effect::Reload)
    }
    fn set_shared(&mut self, value: Option<bool>, e: &mut Vec<Effect>) {
        if self.shared != value {
            self.shared = value;
            e.push(Effect::SharedOutput(value));
        }
        self.stacking(value == Some(true), e)
    }
    fn stacking(&mut self, wanted: bool, e: &mut Vec<Effect>) {
        if self.stacking_requested != wanted {
            self.stacking_requested = wanted;
            e.push(Effect::Reconcile(wanted))
        }
    }
    fn refresh_output(&mut self, e: &mut Vec<Effect>) {
        if !self.running {
            self.set_shared(None, e);
            self.probe = Id(0);
            return;
        }
        self.stacking(false, e);
        if self.drag.is_none() {
            self.probe = self.id();
            e.push(Effect::Probe(self.probe))
        }
    }
}
