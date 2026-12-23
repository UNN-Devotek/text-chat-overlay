use super::*;
impl Window {
    fn place(&mut self, b: Bounds, e: &mut Vec<Effect>) {
        let resized = self.bounds.width != b.width || self.bounds.height != b.height;
        self.observed = None;
        self.bounds = b;
        e.push(Effect::Place(self.placement()));
        if resized {
            self.invalidate(e)
        }
    }
    pub(super) fn grow(&mut self, e: &mut Vec<Effect>) {
        let b = self.monitor.fit(
            Bounds {
                width: self.bounds.width.max(560),
                height: self.bounds.height.max(720),
                ..self.bounds
            },
            280,
        );
        if b != self.bounds {
            self.modal_restore.get_or_insert(self.saved);
            self.place(b, e);
            self.position();
        }
    }
    fn position(&mut self) {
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
                            x: self.bounds.x,
                            y: self.bounds.y,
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
        self.restore_on(now, b, geometry::nearest(&self.monitors, x, y, false), e)
    }
    pub(super) fn restore_on(
        &mut self,
        now: Duration,
        b: Bounds,
        monitor: Monitor,
        e: &mut Vec<Effect>,
    ) {
        self.cancel_size(e);
        self.end_gesture(now, e);
        self.expand(now, true, e);
        self.modal_restore = None;
        self.monitor = monitor;
        self.saved = self.monitor.fit(b, 280);
        self.limits(e);
        self.place(self.saved, e);
        self.invalidate(e);
        self.save = None;
        e.push(Effect::Persist(self.saved));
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
        if width == 0
            || height == 0
            || self.status.minimized
            || self.temporary
            || modal && self.panel == Panel::None
        {
            e.push(Effect::SizeResult(None));
            return;
        }
        self.cancel_size(e);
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
        if self
            .drag
            .as_ref()
            .is_some_and(|d| d.mode == GestureMode::Captured)
            && !temporary
        {
            return;
        }
        let client_changed = self.client() != rect;
        self.observed = Some(rect);
        let m = geometry::nearest(&self.monitors, rect.x, rect.y, true);
        let changed = self.monitor != m;
        self.monitor = m;
        let b = m.bounds(rect);
        self.temporary = temporary;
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
        if self.mode != WindowMode::Expanded {
            if self.mode == WindowMode::Collapsed && client_changed {
                self.invalidate(e)
            }
            if self.mode == WindowMode::Collapsed
                && now >= self.transition_at + Duration::from_millis(550)
            {
                self.repair = Some(now + Duration::from_millis(60))
            }
            return;
        }
        let fit = m.fit(b, 280);
        if fit != b {
            self.place(fit, e)
        } else {
            self.bounds = b
        }
        self.position();
        if self.modal_restore.is_none()
            && (self.saved.width.abs_diff(fit.width) > 2
                || self.saved.height.abs_diff(fit.height) > 2)
        {
            self.saved = fit
        }
        self.save = Some(now + Duration::from_millis(400));
        if changed {
            self.limits(e)
        }
        self.invalidate(e);
        if self.drag.is_none() {
            self.refresh_output(e)
        }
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
                if edge != Edge::Drag
                    && (self.panel != Panel::None || self.mode != WindowMode::Expanded)
                {
                    return;
                }
                self.expand(now, true, e);
                let mode = if edge == Edge::Drag && self.host == Host::Linux {
                    GestureMode::Captured
                } else {
                    GestureMode::Native
                };
                self.probe = Id(0);
                self.set_shared(None, e);
                self.drag = Some(Drag {
                    mode,
                    start: self.bounds,
                    dx: 0.,
                    dy: 0.,
                });
                self.input(true, e);
                e.push(Effect::Begin(edge, mode))
            }
            Gesture::Move { dx, dy } => {
                let Some(d) = &mut self.drag else { return };
                if d.mode != GestureMode::Captured || !dx.is_finite() || !dy.is_finite() {
                    return;
                }
                d.dx += dx;
                d.dy += dy;
                let x = d
                    .start
                    .x
                    .unwrap_or_default()
                    .saturating_add(d.dx.round() as i32);
                let y = d
                    .start
                    .y
                    .unwrap_or_default()
                    .saturating_add(d.dy.round() as i32);
                let m = geometry::nearest(&self.monitors, x, y, false);
                let b = m.fit(
                    Bounds {
                        x: Some(x),
                        y: Some(y),
                        ..d.start
                    },
                    280,
                );
                if self.monitor != m {
                    self.monitor = m;
                    self.invalidate(e);
                    self.limits(e)
                }
                if b != self.bounds {
                    self.place(b, e);
                    self.position()
                }
            }
            Gesture::End | Gesture::Cancel => self.end_gesture(now, e),
        }
    }
    pub(super) fn end_gesture(&mut self, now: Duration, e: &mut Vec<Effect>) {
        if self.drag.take().is_none() {
            return;
        }
        if self.status.visible && !self.status.minimized {
            e.push(Effect::Topmost(true))
        }
        self.save = Some(now + Duration::from_millis(400));
        self.refresh_output(e)
    }
}
