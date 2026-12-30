use crate::{platform::PhysicalRect as Rect, settings::model::Bounds};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    pub physical: Rect,
    pub work: Rect,
    pub logical_origin: (i32, i32),
    pub scale: f64,
}

fn distance(x: i32, y: i32, r: Rect) -> f64 {
    let axis = |v: i32, start: i32, len: u32| {
        let d = f64::from(v) - f64::from(start);
        d - d.clamp(0., f64::from(len.saturating_sub(1)))
    };
    axis(x, r.x, r.width).powi(2) + axis(y, r.y, r.height).powi(2)
}
pub(super) fn nearest(monitors: &[Monitor], x: i32, y: i32, physical: bool) -> Monitor {
    let score = |m: &Monitor| {
        distance(
            x,
            y,
            if physical {
                m.physical
            } else {
                m.logical(m.physical)
            },
        )
    };
    monitors
        .iter()
        .min_by(|a, b| score(a).total_cmp(&score(b)))
        .copied()
        .unwrap_or(monitors[0])
}
impl Monitor {
    pub(super) fn valid(&self) -> bool {
        self.scale.is_finite()
            && self.scale > 0.
            && self.work.width > 0
            && self.work.height > 0
            && self.physical.width > 0
            && self.physical.height > 0
    }
    fn logical(self, r: Rect) -> Rect {
        let pos = |v: i32, p: i32, l: i32| {
            (f64::from(l) + (f64::from(v) - f64::from(p)) / self.scale).round() as i32
        };
        let len = |v: u32| ((f64::from(v) / self.scale).round() as u32).max(1);
        Rect {
            x: pos(r.x, self.physical.x, self.logical_origin.0),
            y: pos(r.y, self.physical.y, self.logical_origin.1),
            width: len(r.width),
            height: len(r.height),
        }
    }
    pub fn bounds(self, r: Rect) -> Bounds {
        let r = self.logical(r);
        Bounds {
            x: Some(r.x),
            y: Some(r.y),
            width: r.width,
            height: r.height,
        }
    }
    pub fn physical_bounds(self, b: Bounds) -> Rect {
        let pos = |v: Option<i32>, p: i32, l: i32| {
            (f64::from(p) + (f64::from(v.unwrap_or(l)) - f64::from(l)) * self.scale).round() as i32
        };
        let len = |v: u32| ((f64::from(v) * self.scale).round() as u32).max(1);
        Rect {
            x: pos(b.x, self.physical.x, self.logical_origin.0),
            y: pos(b.y, self.physical.y, self.logical_origin.1),
            width: len(b.width),
            height: len(b.height),
        }
    }
    /// In the middle of the work area.
    pub(super) fn center(self, b: Bounds) -> Bounds {
        let area = self.logical(self.work);
        let middle = |start: i32, free: u32, size: u32| start + (free as i32 - size as i32) / 2;
        Bounds {
            x: Some(middle(area.x, area.width, b.width)),
            y: Some(middle(area.y, area.height, b.height)),
            ..b
        }
    }
    /// Cuts off what lies outside the work area.
    pub(super) fn clip(self, b: Bounds) -> Bounds {
        let area = self.logical(self.work);
        let axis = |v: Option<i32>, len: u32, start: i32, space: u32| {
            let v = v.unwrap_or(start);
            let end = v
                .saturating_add_unsigned(len)
                .min(start.saturating_add_unsigned(space));
            let v = v.max(start);
            (Some(v), end.saturating_sub(v).max(1) as u32)
        };
        let (x, width) = axis(b.x, b.width, area.x, area.width);
        let (y, height) = axis(b.y, b.height, area.y, area.height);
        Bounds {
            x,
            y,
            width,
            height,
        }
    }
    pub(super) fn fit(self, b: Bounds, min_height: u32) -> Bounds {
        let area = self.logical(self.work);
        let width = b.width.max(320).min(area.width);
        let height = b.height.max(min_height).min(area.height);
        let axis = |v: Option<i32>, default: u32, start: i32, space: u32| {
            Some(
                v.unwrap_or(start.saturating_add_unsigned(default))
                    .clamp(start, start.saturating_add_unsigned(space)),
            )
        };
        let (free_width, free_height) = (area.width - width, area.height - height);
        // The chat window of the game is at the top left and shows the code that links an account.
        Bounds {
            x: axis(b.x, 60, area.x, free_width),
            y: axis(b.y, free_height / 2, area.y, free_height),
            width,
            height,
        }
    }
}

pub(super) fn shared(monitors: &[Monitor], game: (i32, i32), overlay: Rect) -> Option<bool> {
    let overlap = |a: i32, w: u32, b: i32, h: u32| {
        let end = (i64::from(a) + i64::from(w)).min(i64::from(b) + i64::from(h));
        (end - i64::from(a.max(b))).max(0) as u64
    };
    let mut origin = None;
    let mut best = None;
    let mut max = 0;
    for (i, m) in monitors.iter().enumerate() {
        let r = m.physical;
        if distance(game.0, game.1, r) == 0. && origin.replace(i).is_some() {
            return None;
        }
        let area = overlap(r.x, r.width, overlay.x, overlay.width)
            * overlap(r.y, r.height, overlay.y, overlay.height);
        if area > max {
            max = area;
            best = Some(i)
        } else if area == max {
            best = None
        }
    }
    Some(origin? == best?)
}
