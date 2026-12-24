use super::*;
impl Window {
    pub(super) fn limits(&self, e: &mut Vec<Effect>) {
        let collapsed = matches!(self.mode, WindowMode::Collapsed | WindowMode::Collapsing);
        let min_height = if collapsed {
            self.strip
        } else {
            self.bounds.height.min(280)
        };
        let work = self.monitor.bounds(self.monitor.work);
        let max_height = if self.mode == WindowMode::Collapsed {
            self.strip
        } else {
            work.height
        };
        e.push(Effect::Limits {
            min: (320.min(work.width), min_height.min(work.height)),
            max: collapsed.then_some((self.bounds.width, max_height)),
        })
    }
    pub(super) fn collapse(&mut self, now: Duration, height: u32, e: &mut Vec<Effect>) {
        if self.drag.is_some()
            || self.panel != Panel::None
            || self.size.is_some()
            || self.temporary
            || !self.status.visible
            || self.status.minimized
            || height == 0
            || height >= self.bounds.height
            || matches!(self.mode, WindowMode::Collapsed | WindowMode::Collapsing)
        {
            return;
        }
        self.motion = None;
        self.mode = WindowMode::Collapsing;
        self.collapse = self.id();
        self.strip = height;
        self.transition_at = now;
        self.invalidate(e);
    }
    pub(super) fn settle(&mut self, now: Duration, id: Id, e: &mut Vec<Effect>) {
        if id != self.collapse || self.mode != WindowMode::Collapsing || self.motion.is_some() {
            return;
        }
        self.limits(e);
        self.start(now, self.strip, e)
    }
    fn start(&mut self, now: Duration, to: u32, e: &mut Vec<Effect>) {
        self.motion = Some(Motion {
            start: now,
            from: self.bounds.height,
            to,
            next: now,
        });
        self.animate(now, e)
    }
    pub(super) fn expand(&mut self, now: Duration, force: bool, e: &mut Vec<Effect>) {
        if self.mode == WindowMode::Expanded || (!force && self.mode == WindowMode::Expanding) {
            return;
        }
        self.repair = None;
        self.motion = None;
        self.collapse = self.id();
        self.mode = WindowMode::Expanding;
        self.limits(e);
        let target = self.monitor.fit(self.saved, 280);
        if !self.temporary && (self.bounds.x, self.bounds.y) != (target.x, target.y) {
            // The desktop can move the strip to a place where the whole window has no room.
            self.bounds.x = target.x;
            self.bounds.y = target.y;
            self.position();
            if self.home.is_none() {
                self.save_soon(now);
            }
        }
        if force {
            self.finish(now, target.height, e);
            e.push(Effect::Wake)
        } else {
            self.start(now, target.height, e)
        }
    }
    fn height(&mut self, height: u32, e: &mut Vec<Effect>) {
        if self.bounds.height != height {
            self.observed = None;
            self.bounds.height = height;
            e.push(Effect::Place(self.placement()));
            self.invalidate(e);
        }
    }
    fn finish(&mut self, now: Duration, height: u32, e: &mut Vec<Effect>) {
        self.motion = None;
        self.transition_at = now;
        self.mode = if self.mode == WindowMode::Expanding {
            WindowMode::Expanded
        } else {
            WindowMode::Collapsed
        };
        self.height(height, e);
        self.limits(e);
    }
    pub(super) fn animate(&mut self, now: Duration, e: &mut Vec<Effect>) {
        if self.repair.is_some_and(|t| t <= now) {
            self.repair = None;
            self.transition_at = now;
            self.limits(e);
            self.bounds.height = self.strip;
            e.push(Effect::Place(self.placement()));
            self.invalidate(e)
        }
        let Some(m) = &mut self.motion else { return };
        if now < m.next {
            return;
        }
        let t = now.saturating_sub(m.start).as_secs_f64() / 0.24;
        let to = m.to;
        if t >= 1. || m.from.abs_diff(to) < 2 {
            self.finish(now, to, e);
            return;
        }
        let height = f64::from(to) + (f64::from(m.from) - f64::from(to)) * (1. - t).powi(3);
        m.next = (now + Duration::from_millis(12)).min(m.start + Duration::from_millis(240));
        self.height(height.round() as u32, e)
    }
}
