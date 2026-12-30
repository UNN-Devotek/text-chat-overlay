use super::*;
impl Window {
    pub(super) fn cancel(&mut self) {
        self.activation = None;
        self.blur = None;
        self.guard = None;
    }
    fn request(&mut self, now: Duration, target: Target, composer: bool, e: &mut Vec<Effect>) {
        let id = self.id();
        let timeout = match (self.host, target) {
            (Host::Windows, Target::Game) => 3000,
            (Host::Windows, Target::Overlay) => 0,
            (Host::Linux, _) => 500,
        };
        self.activation = Some(Activation {
            id,
            target,
            composer,
            until: now + Duration::from_millis(timeout),
        });
        e.push(Effect::Activate {
            target,
            generation: id,
        })
    }
    pub(super) fn show(&mut self, now: Duration, kind: Show, e: &mut Vec<Effect>) {
        if kind != Show::Passive {
            self.cancel();
            if matches!(kind, Show::Composer | Show::Interactive)
                && self.pointer == PointerMode::Manual
            {
                self.pointer = PointerMode::Normal
            }
            self.guard = Some(now + Duration::from_millis(800));
        }
        self.expand(now, true, e);
        if self.pointer == PointerMode::Automatic
            && self.regions.is_none()
            && !e.contains(&Effect::Remeasure)
        {
            e.push(Effect::Remeasure)
        }
        self.input(true, e);
        if self.status.minimized {
            e.push(Effect::Restore)
        }
        e.extend([Effect::ShowPassive, Effect::Topmost(true)]);
        if kind != Show::Passive && self.focusable {
            self.request(now, Target::Overlay, kind == Show::Composer, e);
        }
    }
    pub(super) fn return_game(&mut self, now: Duration, e: &mut Vec<Effect>) {
        self.cancel();
        if !self.running || !self.status.focused {
            return;
        }
        self.blur = Some(now + Duration::from_millis(100));
        e.push(Effect::Blur);
        self.request(now, Target::Game, false, e)
    }
    pub(super) fn verify(
        &mut self,
        now: Duration,
        id: Id,
        result: Result<Owner, WindowError>,
        e: &mut Vec<Effect>,
    ) {
        let Some(a) = &self.activation else { return };
        if id != a.id {
            return;
        }
        let target = a.target;
        let success = matches!(
            (target, result),
            (Target::Overlay, Ok(Owner::Overlay)) | (Target::Game, Ok(Owner::Game))
        );
        if success && (now <= a.until || (self.host == Host::Windows && target == Target::Overlay))
        {
            if target == Target::Overlay {
                e.push(Effect::FocusWebview);
                if a.composer && self.panel == Panel::None {
                    e.push(Effect::FocusComposer)
                }
            }
        } else {
            let error = match result {
                Err(error) => error,
                _ if now > a.until => WindowError::TimedOut,
                Ok(Owner::Other) if target == Target::Game => WindowError::Denied,
                _ if self.host == Host::Windows && target == Target::Overlay => WindowError::Denied,
                _ if now == a.until => WindowError::TimedOut,
                _ => return,
            };
            e.push(Effect::ActivationFailed(target, error))
        }
        self.activation = None;
    }
    pub(super) fn confirm(&mut self, now: Duration, status: Status, e: &mut Vec<Effect>) {
        let old = self.status;
        self.status = status;
        if !status.visible || status.minimized {
            self.regions = None;
            self.applied = None;
            self.pending = None;
            if self
                .activation
                .as_ref()
                .is_some_and(|a| a.target == Target::Overlay)
            {
                self.cancel()
            }
            if old.visible && !old.minimized {
                self.generation = self.id();
                self.cancel_size(e);
                e.push(Effect::Topmost(false))
            }
        } else if !old.visible || old.minimized {
            if old.minimized && self.observed.is_none() {
                // The system ignored the placement of a minimized window.
                e.push(Effect::Place(self.placement()))
            }
            self.settling = Some((self.client(), now + SETTLE));
            e.push(Effect::Topmost(true));
            if self.regions.is_none() {
                e.push(Effect::Remeasure)
            }
        }
        if old.focused && !status.focused || !status.visible || status.minimized {
            if old.focused
                && !status.focused
                && self
                    .activation
                    .as_ref()
                    .is_some_and(|a| a.target == Target::Overlay)
            {
                self.cancel()
            }
            self.context(types::InputContext::Normal, e);
            self.end_gesture(now, e);
        }
    }
    pub(super) fn pointer(&mut self, now: Duration, mode: PointerMode, e: &mut Vec<Effect>) {
        let was = self.pointer;
        self.pointer = mode;
        if self.panel != Panel::None
            || self.drag.is_some()
            || !self.status.visible
            || self.status.minimized
        {
            return;
        }
        if mode == PointerMode::Manual && was != mode {
            self.return_game(now, e)
        }
        if was == PointerMode::Manual && mode != was && self.game_owns_pointer {
            self.show(now, Show::Active, e)
        }
    }
}
