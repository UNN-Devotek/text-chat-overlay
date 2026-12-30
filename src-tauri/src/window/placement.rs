use super::*;
/// Logical pixels of travel that tell a drag of the maximized window from a click on its header.
const DRAG_START: f64 = 4.;
impl Drag {
    pub(super) fn is_captured(&self) -> bool {
        self.mode == GestureMode::Captured
    }
    /// The place after this much physical travel. Logical positions have gaps between scaled displays.
    fn moved(&self, dx: f64, dy: f64, monitors: &[Monitor]) -> (Monitor, Bounds) {
        let mut rect = self.monitor.physical_bounds(self.start);
        rect.x = rect.x.saturating_add(dx.round() as i32);
        rect.y = rect.y.saturating_add(dy.round() as i32);
        let monitor = geometry::nearest(monitors, rect.x, rect.y, true);
        let bounds = Bounds {
            width: self.start.width,
            height: self.start.height,
            ..monitor.bounds(rect)
        };
        (monitor, bounds)
    }
    /// The rectangle after this much logical travel. The opposite edges stay.
    fn resized(&self, dx: f64, dy: f64) -> Bounds {
        use Edge::*;
        let (dx, dy) = (dx.round() as i32, dy.round() as i32);
        let shift =
            |start: Option<i32>, delta| Some(start.unwrap_or_default().saturating_add(delta));
        let mut b = self.start;
        if matches!(self.edge, E | Ne | Se) {
            b.width = b.width.saturating_add_signed(dx).max(320);
        }
        if matches!(self.edge, S | Se | Sw) {
            b.height = b.height.saturating_add_signed(dy).max(280);
        }
        if matches!(self.edge, W | Nw | Sw) {
            let width = b.width.saturating_sub_signed(dx).max(320);
            b.x = shift(b.x, b.width as i32 - width as i32);
            b.width = width;
        }
        if matches!(self.edge, N | Ne | Nw) {
            let height = b.height.saturating_sub_signed(dy).max(280);
            b.y = shift(b.y, b.height as i32 - height as i32);
            b.height = height;
        }
        b
    }
}
impl Window {
    fn place(&mut self, b: Bounds, e: &mut Vec<Effect>) {
        let resized = self.bounds.width != b.width || self.bounds.height != b.height;
        self.observed = None;
        self.temporary = false;
        self.bounds = b;
        e.push(Effect::Place(self.placement()));
        if resized {
            self.invalidate(e)
        }
    }
    pub(super) fn grow(&mut self, e: &mut Vec<Effect>) {
        if self.temporary && self.bounds.width >= 560 && self.bounds.height >= 720 {
            return;
        }
        let base = if self.temporary {
            self.saved
        } else {
            self.bounds
        };
        let b = self.monitor.fit(
            Bounds {
                width: base.width.max(560),
                height: base.height.max(720),
                ..base
            },
            280,
        );
        if b != base {
            self.modal_restore.get_or_insert(self.saved);
            self.place(b, e);
            self.position();
        }
    }
    pub(super) fn position(&mut self) {
        if self.temporary {
            return;
        }
        self.saved.x = self.bounds.x;
        self.saved.y = self.bounds.y
    }
    pub(super) fn panel(&mut self, now: Duration, panel: Panel, e: &mut Vec<Effect>) {
        if self.panel == panel {
            return;
        }
        self.cancel_size(e);
        self.end_gesture(now, e);
        self.panel = panel;
        self.expand(now, true, e);
        if panel == Panel::None {
            if let Some(b) = self.modal_restore.take() {
                self.place(
                    self.monitor.fit(
                        Bounds {
                            x: self.saved.x,
                            y: self.saved.y,
                            ..b
                        },
                        280,
                    ),
                    e,
                );
                self.position()
            }
        } else {
            self.grow(e)
        }
        self.invalidate(e);
        self.refresh_output(e)
    }
    pub(super) fn preset(&mut self, now: Duration, b: Bounds, e: &mut Vec<Effect>) {
        let (Some(x), Some(y)) = (b.x, b.y) else {
            return;
        };
        self.restore_on(now, b, geometry::nearest(&self.monitors, x, y, false), e);
        e.push(Effect::Persist(self.saved));
    }
    pub(super) fn displays(&mut self, now: Duration, monitors: Vec<Monitor>, e: &mut Vec<Effect>) {
        // Windows also reports changes that leave every monitor as it was.
        if self.monitors == monitors {
            return;
        }
        let client = self.client();
        let previous_monitors = std::mem::replace(&mut self.monitors, monitors);
        if self.drag.as_ref().is_some_and(|d| !d.is_captured()) {
            // The system moves the window. The end of the gesture places it for the new scale.
            self.monitor = geometry::nearest(&self.monitors, client.x, client.y, true);
            self.bounds = self.monitor.bounds(client);
            return;
        }
        self.end_gesture(now, e);
        let (ordinary, monitor) = self.home.unwrap_or_else(|| {
            let monitor = match (self.temporary, self.saved.x, self.saved.y) {
                (true, Some(x), Some(y)) => geometry::nearest(&previous_monitors, x, y, false),
                _ => self.monitor,
            };
            (self.saved, Some(monitor))
        });
        let (wanted, destination) = match monitor {
            Some(monitor) => {
                let origin = monitor.physical_bounds(ordinary);
                let destination = geometry::nearest(&self.monitors, origin.x, origin.y, true);
                let position = destination.bounds(origin);
                let wanted = Bounds {
                    x: position.x,
                    y: position.y,
                    ..ordinary
                };
                (wanted, destination)
            }
            None => {
                let (x, y) = (
                    ordinary.x.unwrap_or_default(),
                    ordinary.y.unwrap_or_default(),
                );
                (ordinary, geometry::nearest(&self.monitors, x, y, false))
            }
        };
        self.restore_on(now, wanted, destination, e);
        self.home = (self.saved != wanted).then_some((ordinary, monitor));
        e.push(Effect::Persist(self.expanded_bounds()));
        if self.panel != Panel::None {
            self.grow(e)
        }
    }
    fn restore_on(&mut self, now: Duration, b: Bounds, monitor: Monitor, e: &mut Vec<Effect>) {
        self.cancel_size(e);
        self.end_gesture(now, e);
        self.expand(now, true, e);
        self.modal_restore = None;
        self.home = None;
        self.monitor = monitor;
        self.saved = self.monitor.fit(b, 280);
        self.limits(e);
        self.place(self.saved, e);
        self.invalidate(e);
        self.save = None;
        self.refresh_output(e)
    }
    pub(super) fn cancel_size(&mut self, e: &mut Vec<Effect>) {
        if self.size.take().is_some() {
            e.push(Effect::SizeResult(None))
        }
    }
    pub(super) fn size(
        &mut self,
        now: Duration,
        width: u32,
        height: u32,
        modal: bool,
        e: &mut Vec<Effect>,
    ) {
        // The answers follow the order of the requests.
        self.cancel_size(e);
        if width == 0
            || height == 0
            || self.status.minimized
            || self.temporary
            || modal && self.panel == Panel::None
        {
            e.push(Effect::SizeResult(None));
            return;
        }
        self.expand(now, true, e);
        let target = self.monitor.fit(
            Bounds {
                width,
                height,
                ..self.bounds
            },
            280,
        );
        self.size = Some(PendingSize {
            id: self.id(),
            at: Some(now + Duration::from_millis(250)),
            target,
            modal,
        });
        e.push(Effect::Place(self.monitor.physical_bounds(target)))
    }
    pub(super) fn readback(
        &mut self,
        generation: Id,
        rect: Option<PhysicalRect>,
        e: &mut Vec<Effect>,
    ) {
        if !self.size.as_ref().is_some_and(|s| s.id == generation) {
            return;
        }
        let Some(rect) = rect
            .filter(|r| r.width > 0 && r.height > 0 && !self.status.minimized && !self.temporary)
        else {
            self.cancel_size(e);
            return;
        };
        self.observed = Some(rect);
        self.monitor = geometry::nearest(&self.monitors, rect.x, rect.y, true);
        let b = self.monitor.bounds(rect);
        self.complete_size(b, e)
    }
    fn complete_size(&mut self, b: Bounds, e: &mut Vec<Effect>) {
        let Some(s) = self.size.take() else { return };
        self.bounds = b;
        if s.modal {
            if (self.saved.width, self.saved.height) != (b.width, b.height) {
                self.modal_restore.get_or_insert(self.saved);
            }
            self.position()
        } else {
            self.saved = b;
            self.home = None;
            self.modal_restore = None;
            self.save = None;
            e.push(Effect::Persist(b));
        }
        self.invalidate(e);
        self.refresh_output(e);
        e.push(Effect::SizeResult(Some(b)))
    }
    pub(super) fn observe(
        &mut self,
        now: Duration,
        rect: PhysicalRect,
        temporary: bool,
        e: &mut Vec<Effect>,
    ) {
        if self.status.minimized || rect.width == 0 || rect.height == 0 {
            return;
        }
        if self.drag.as_ref().is_some_and(Drag::is_captured) && !temporary {
            return;
        }
        if !temporary && self.is_settling(now, rect) {
            return;
        }
        let previous = self.client();
        let client_changed = previous != rect;
        self.observed = Some(rect);
        let m = geometry::nearest(&self.monitors, rect.x, rect.y, true);
        let changed = self.monitor != m;
        self.monitor = m;
        let b = m.bounds(rect);
        self.temporary = temporary;
        if self.drag.is_some() {
            self.bounds = b;
            return;
        }
        if temporary {
            self.cancel_size(e);
            if b != self.bounds || changed || client_changed {
                self.bounds = b;
                self.invalidate(e);
                self.refresh_output(e)
            }
            return;
        }
        if let Some(s) = &self.size {
            if b.width == s.target.width && b.height == s.target.height {
                self.complete_size(b, e)
            }
            return;
        }
        if b == self.bounds && !changed && !client_changed {
            return;
        }
        if self.mode == WindowMode::Collapsed {
            if (self.bounds.x, self.bounds.y) != (b.x, b.y) {
                self.bounds.x = b.x;
                self.bounds.y = b.y;
                self.position();
                self.save_soon(now);
                self.refresh_output(e);
            }
            if (previous.width, previous.height) != (rect.width, rect.height) {
                self.invalidate(e);
                self.repair = (!self.is_hidden()
                    && now >= self.transition_at + Duration::from_millis(550)
                    && (b.width, b.height) != (self.bounds.width, self.strip))
                    .then_some(now + Duration::from_millis(60));
            }
            return;
        }
        if self.mode != WindowMode::Expanded {
            return;
        }
        self.commit_geometry(now, b, changed, e);
        self.refresh_output(e)
    }
    fn is_settling(&self, now: Duration, rect: PhysicalRect) -> bool {
        self.drag.is_none()
            && self.size.is_none()
            && self
                .settling
                .is_some_and(|(wanted, until)| rect != wanted && now < until)
    }
    fn commit_geometry(&mut self, now: Duration, b: Bounds, changed: bool, e: &mut Vec<Effect>) {
        let fit = self.monitor.fit(b, 280);
        if self.monitor.bounds(self.client()) != fit {
            self.place(fit, e)
        } else {
            self.bounds = fit
        }
        self.position();
        if self.modal_restore.is_none()
            && (self.saved.width.abs_diff(fit.width) > 2
                || self.saved.height.abs_diff(fit.height) > 2)
        {
            self.saved = fit
        }
        self.save_soon(now);
        if changed {
            self.limits(e)
        }
        self.invalidate(e);
    }
    pub(super) fn gesture(&mut self, now: Duration, g: Gesture, e: &mut Vec<Effect>) {
        match g {
            Gesture::Begin { edge } => {
                if self.drag.is_some()
                    || !self.status.visible
                    || self.status.minimized
                    || self.size.is_some()
                {
                    return;
                }
                if edge != Edge::Drag && self.mode != WindowMode::Expanded {
                    return;
                }
                self.expand(now, true, e);
                let mode = if self.host == Host::Windows && edge == Edge::Drag {
                    GestureMode::Native
                } else {
                    GestureMode::Captured
                };
                self.probe = Id(0);
                self.stacking(false, e);
                // A drag of a maximized or snapped window restores its ordinary size.
                let size = if self.temporary && edge == Edge::Drag {
                    self.saved
                } else {
                    self.bounds
                };
                self.drag = Some(Drag {
                    edge,
                    mode,
                    origin: self.bounds,
                    start: Bounds {
                        width: size.width,
                        height: size.height,
                        ..self.bounds
                    },
                    monitor: self.monitor,
                    placed: false,
                    pointer: None,
                });
                self.input(true, e);
                e.push(Effect::Begin(mode));
                if mode == GestureMode::Captured {
                    e.push(Effect::Track)
                }
            }
            Gesture::Move => {
                if self.drag.as_ref().is_some_and(Drag::is_captured) {
                    e.push(Effect::Track)
                }
            }
            Gesture::End | Gesture::Cancel => self.end_gesture(now, e),
        }
    }
    pub(super) fn drag_to(&mut self, x: f64, y: f64, e: &mut Vec<Effect>) {
        let Some(d) = &mut self.drag else { return };
        let start = *d.pointer.get_or_insert((x, y));
        let (dx, dy) = (x - start.0, y - start.1);
        let scale = d.monitor.scale;
        if self.temporary && dx.abs().max(dy.abs()) < DRAG_START * scale {
            return;
        }
        let (m, b) = if d.edge == Edge::Drag {
            d.moved(dx, dy, &self.monitors)
        } else {
            (d.monitor, d.monitor.clip(d.resized(dx / scale, dy / scale)))
        };
        let b = m.fit(b, 280);
        let changed_monitor = self.monitor != m;
        let place = b != self.bounds || changed_monitor;
        d.placed |= place;
        if changed_monitor {
            self.monitor = m;
            self.invalidate(e);
            self.limits(e)
        }
        if place {
            self.place(b, e);
            self.position()
        }
    }
    pub(super) fn end_gesture(&mut self, now: Duration, e: &mut Vec<Effect>) {
        let Some(drag) = self.drag.take() else { return };
        if drag.placed {
            // The bounds that the desktop reported meanwhile were ignored.
            self.settling = Some((self.placement(), now + SETTLE));
        }
        if self.temporary {
            self.invalidate(e);
        } else if self.bounds != drag.origin {
            match drag.mode {
                GestureMode::Native => {
                    let b = Bounds {
                        width: drag.start.width,
                        height: drag.start.height,
                        ..self.bounds
                    };
                    self.commit_geometry(now, b, true, e)
                }
                GestureMode::Captured if drag.edge == Edge::Drag => self.save_soon(now),
                GestureMode::Captured => {
                    self.modal_restore = None;
                    self.commit_geometry(now, self.bounds, false, e)
                }
            }
        }
        if self.shutdown {
            return;
        }
        if self.status.visible && !self.status.minimized {
            e.push(Effect::Topmost(true))
        }
        self.refresh_output(e)
    }
    pub(super) fn save_soon(&mut self, now: Duration) {
        self.home = None;
        self.save = Some(now + Duration::from_millis(400));
    }
}
