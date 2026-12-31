use super::*;

fn regions(layout: Measurement, client: PhysicalRect) -> Option<Vec<PhysicalRect>> {
    let mut result = Vec::new();
    let scale = |extent: u32, viewport: f64| f64::from(extent) / viewport;
    let sx = scale(client.width, layout.width);
    let sy = scale(client.height, layout.height);
    if ![sx, sy].into_iter().all(|v| v.is_finite() && v > 0.) {
        return None;
    }
    for r in layout.regions {
        let right = r.x + r.width;
        let bottom = r.y + r.height;
        if ![r.x, r.y, right, bottom].into_iter().all(f64::is_finite)
            || r.width <= 0.
            || r.height <= 0.
            || r.x < 0.
            || r.y < 0.
            || right > layout.width
            || bottom > layout.height
        {
            return None;
        }
        let x = (r.x * sx).floor() as i32;
        let y = (r.y * sy).floor() as i32;
        let width = ((right * sx).ceil() as u32)
            .min(client.width)
            .checked_sub(x as u32)?;
        let height = ((bottom * sy).ceil() as u32)
            .min(client.height)
            .checked_sub(y as u32)?;
        if width == 0 || height == 0 {
            return None;
        }
        result.push(PhysicalRect {
            x,
            y,
            width,
            height,
        })
    }
    Some(result)
}

impl Window {
    pub(super) fn invalidate(&mut self, e: &mut Vec<Effect>) {
        if e.contains(&Effect::Remeasure) {
            return;
        }
        self.generation = self.id();
        self.regions = None;
        e.push(Effect::Remeasure)
    }
    pub(super) fn context(&mut self, value: types::InputContext, e: &mut Vec<Effect>) {
        if self.context != value {
            self.context = value;
            e.push(Effect::Context(value))
        }
    }
    pub(super) fn layout(&mut self, layout: Measurement, e: &mut Vec<Effect>) {
        if layout.generation != self.generation {
            e.push(Effect::Remeasure);
            return;
        }
        // On Linux the page has no size before the first map. It measures again after that.
        let is_mapped = layout.width != 0. || layout.height != 0.;
        let context = layout.context;
        self.page_width = is_mapped.then_some(layout.width);
        self.regions = regions(layout, self.client());
        if self.regions.is_none() && is_mapped {
            e.push(Effect::Remeasure);
            return;
        }
        self.context(context, e);
        if !self.ready {
            self.ready = true;
            self.reload = None;
            self.page_limit = PAGE_LIMIT;
            e.push(Effect::Ready)
        }
    }
    pub(super) fn surface(&self) -> InputSurface {
        if self.panel != Panel::None || self.drag.as_ref().is_some_and(Drag::is_captured) {
            return InputSurface::Whole;
        }
        if self.pointer == PointerMode::Manual {
            return InputSurface::Empty;
        }
        let client = self.client();
        let clipped = self.mode == WindowMode::Collapsed && !self.is_hidden();
        let height = if clipped {
            self.monitor
                .physical_bounds(Bounds {
                    height: self.strip,
                    ..self.bounds
                })
                .height
                .min(client.height)
        } else {
            client.height
        };
        if self.pointer == PointerMode::Automatic && !self.is_hidden() {
            let Some(regions) = &self.regions else {
                return InputSurface::Empty;
            };
            let mut visible = regions.clone();
            visible.retain_mut(|r| {
                r.height = r.height.min(height.saturating_sub(r.y as u32));
                r.height > 0
            });
            return InputSurface::Regions(visible);
        }
        if self.pointer == PointerMode::Normal
            && self.game_owns_pointer
            && !self.status.focused
            && self.guard.is_none()
        {
            return InputSurface::Empty;
        }
        if clipped {
            return InputSurface::Regions(vec![PhysicalRect {
                x: 0,
                y: 0,
                width: client.width,
                height,
            }]);
        }
        InputSurface::Whole
    }
    pub(super) fn input(&mut self, visible: bool, e: &mut Vec<Effect>) {
        if !visible {
            return;
        }
        let focusable =
            self.pointer != PointerMode::Manual || self.panel != Panel::None || self.drag.is_some();
        if self.focusable != focusable {
            self.focusable = focusable;
            e.push(Effect::Focusable(focusable))
        }
        let surface = self.surface();
        if self
            .pending
            .as_ref()
            .map(|(_, s)| s)
            .or(self.applied.as_ref())
            != Some(&surface)
        {
            let generation = self.id();
            self.pending = Some((generation, surface.clone()));
            e.push(Effect::Apply {
                generation,
                surface,
            });
        }
    }
}
