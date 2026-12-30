use super::*;
impl Window {
    pub(super) fn limits(&self, e: &mut Vec<Effect>) {
        let collapsed = matches!(self.mode, WindowMode::Collapsed | WindowMode::Collapsing)
            && !self.is_hidden();
        let min_height = if collapsed {
            self.strip
        } else {
            self.bounds.height.min(280)
        };
        let work = self.monitor.bounds(self.monitor.work);
        let max_height = if collapsed && self.mode == WindowMode::Collapsed {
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
        let height = self.strip_height(height);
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
        self.mode = WindowMode::Collapsing;
        self.collapse = self.id();
        self.strip = height;
        self.transition_at = now;
        self.invalidate(e);
    }
    /// The full hide has a strip of one pixel. The window keeps its size, so that the pointer
    /// wakes it anywhere in its place.
    pub(super) fn is_hidden(&self) -> bool {
        self.strip == 1 && matches!(self.mode, WindowMode::Collapsed | WindowMode::Collapsing)
    }
    fn strip_height(&self, page: u32) -> u32 {
        let width = f64::from(self.monitor.bounds(self.client()).width);
        match self.page_width {
            Some(page_width) if page > 1 && page_width > 0. => {
                (f64::from(page) * width / page_width).ceil() as u32
            }
            _ => page,
        }
    }
    pub(super) fn settle(&mut self, now: Duration, id: Id, e: &mut Vec<Effect>) {
        if id != self.collapse || self.mode != WindowMode::Collapsing {
            return;
        }
        let height = if self.is_hidden() {
            self.bounds.height
        } else {
            self.strip
        };
        self.limits(e);
        self.finish(now, WindowMode::Collapsed, height, e)
    }
    pub(super) fn expand(&mut self, now: Duration, wake: bool, e: &mut Vec<Effect>) {
        if self.mode == WindowMode::Expanded {
            return;
        }
        self.repair = None;
        self.collapse = self.id();
        self.mode = WindowMode::Expanded;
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
        self.finish(now, WindowMode::Expanded, target.height, e);
        if wake {
            e.push(Effect::Wake)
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
    fn finish(&mut self, now: Duration, mode: WindowMode, height: u32, e: &mut Vec<Effect>) {
        self.transition_at = now;
        self.mode = mode;
        self.height(height, e);
        self.limits(e);
    }
    pub(super) fn repair(&mut self, now: Duration, e: &mut Vec<Effect>) {
        if self.repair.is_some_and(|t| t <= now) {
            self.repair = None;
            self.transition_at = now;
            self.limits(e);
            self.bounds.height = self.strip;
            e.push(Effect::Place(self.placement()));
            self.invalidate(e)
        }
    }
}
