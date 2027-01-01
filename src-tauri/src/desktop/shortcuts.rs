#[cfg(all(feature = "desktop", target_os = "linux"))]
mod linux;
#[cfg(test)]
#[path = "../../../tests/overlay/desktop/shortcuts/tests.rs"]
mod tests;
#[cfg(all(feature = "desktop", windows))]
mod windows;

#[cfg(all(feature = "desktop", target_os = "linux"))]
pub use linux::Adapter;
#[cfg(all(feature = "desktop", windows))]
pub use windows::Adapter;

use crate::settings::bindings;
use crate::{
    ids::Now,
    ipc::types::{Binding, BindingOp, Code, Fault, Key, KeyStatus},
    settings::model::{Action, BindingTarget, Shortcuts},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foreground {
    Game,
    Overlay,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Availability {
    pub foreground: Foreground,
    pub tray: bool,
    pub reserved: BTreeSet<BindingTarget>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub generation: u64,
    pub action: BindingTarget,
    pub key: String,
    pub register: bool,
}

pub enum Event {
    Availability(Availability),
    Reload(Box<Shortcuts>),
    Binding(BindingOp),
    PageExited,
    Completed(u64, Result<(), Code>),
    Pressed(u64),
    Shutdown,
}

#[cfg(feature = "desktop")]
type Dispatch = std::sync::Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    Apply(Operation),
    Fire(BindingTarget),
    Save(Binding),
    Finished(Result<(), Fault>),
    Failed(BindingTarget, Code),
    Idle,
}

struct Grab {
    generation: u64,
    key: String,
}

pub struct Manager {
    settings: Shortcuts,
    availability: Availability,
    active: BTreeMap<BindingTarget, Grab>,
    pending: BTreeSet<BindingTarget>,
    failed: BTreeMap<BindingTarget, Code>,
    last: BTreeMap<BindingTarget, Duration>,
    capture: Option<BindingTarget>,
    edit: Option<(Binding, Shortcuts)>,
    reply: Option<Result<(), Fault>>,
    reload: Option<Box<Shortcuts>>,
    serial: u64,
    flight: Option<Operation>,
    closing: bool,
}

/// A chat message needs these keys. Shift only selects another character.
fn types_text(key: &str) -> bool {
    let key = key.strip_prefix("Shift+").unwrap_or(key);
    key.len() == 1 || key == "Space" || key.starts_with("Numpad")
}

impl Manager {
    pub fn new(settings: Shortcuts, availability: Availability) -> Self {
        Self {
            settings,
            availability,
            active: BTreeMap::new(),
            pending: BTreeSet::new(),
            failed: BTreeMap::new(),
            last: BTreeMap::new(),
            capture: None,
            edit: None,
            reply: None,
            reload: None,
            serial: 0,
            flight: None,
            closing: false,
        }
    }

    fn eligible(&self, action: BindingTarget, key: &str) -> bool {
        if self.closing || self.capture.is_some() || key.is_empty() {
            return false;
        }
        if let BindingTarget::Preset(slot) = action
            && self.settings.presets[usize::from(slot - 1)].is_empty()
        {
            return false;
        }
        match self.availability.foreground {
            Foreground::Game => true,
            Foreground::Overlay => {
                !types_text(key) && !self.availability.reserved.contains(&action)
            }
            Foreground::Other => {
                !self.availability.tray
                    && matches!(
                        action,
                        BindingTarget::Action(Action::Focus | Action::Toggle)
                    )
            }
        }
    }

    pub fn keys(&self) -> Vec<Key> {
        bindings::checked(&self.settings)
            .map(|(action, parsed, duplicate)| {
                let valid = parsed.is_ok();
                let keybind = parsed.unwrap_or_default();
                let status = if !valid {
                    KeyStatus::Unavailable
                } else if duplicate.is_some() {
                    KeyStatus::Conflicting
                } else if let Some(error) = self.failed.get(&action) {
                    if *error == Code::Conflict {
                        KeyStatus::Conflicting
                    } else {
                        KeyStatus::Unavailable
                    }
                } else if !self.eligible(action, &keybind) {
                    if self.pending.contains(&action) {
                        KeyStatus::Pending
                    } else {
                        KeyStatus::Suspended
                    }
                } else if self
                    .active
                    .get(&action)
                    .is_some_and(|grab| grab.key == keybind)
                {
                    KeyStatus::Active
                } else {
                    KeyStatus::Pending
                };
                Key {
                    action,
                    keybind,
                    status,
                }
            })
            .collect()
    }

    fn desired(&self) -> BTreeMap<BindingTarget, String> {
        self.keys()
            .into_iter()
            .filter(|k| {
                self.eligible(k.action, &k.keybind)
                    && matches!(k.status, KeyStatus::Pending | KeyStatus::Active)
            })
            .map(|k| (k.action, k.keybind))
            .collect()
    }

    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        let mut effects = Vec::new();
        match event {
            Event::Completed(id, result) => {
                let Some(op) = self.flight.take_if(|op| op.generation == id) else {
                    return effects;
                };
                self.complete(op, result, &mut effects);
            }
            _ if self.closing => return effects,
            Event::Shutdown => {
                self.closing = true;
                self.failed.clear();
                self.edit = None;
                self.reload = None;
                if self.reply.take().is_some() {
                    effects.push(Effect::Finished(Err(Code::Closing.into())));
                }
            }
            Event::Availability(next) => {
                if self.availability.foreground == Foreground::Overlay
                    && next.foreground != Foreground::Overlay
                {
                    self.cancel_capture(&mut effects);
                }
                if self.availability != next {
                    self.availability = next;
                    // A key that is not tried again keeps its failure.
                    let tried: Vec<_> = self
                        .keys()
                        .into_iter()
                        .filter(|key| self.eligible(key.action, &key.keybind))
                        .collect();
                    for key in tried {
                        self.failed.remove(&key.action);
                    }
                }
            }
            Event::Reload(settings) => {
                if self.reply.is_some() {
                    self.reload = Some(settings);
                    return effects;
                }
                self.reload_settings(*settings);
            }
            Event::Binding(op) => {
                if matches!(op, BindingOp::Cancel) {
                    self.cancel_capture(&mut effects);
                }
                if let Err(error) = self.begin(op) {
                    return vec![Effect::Finished(Err(error))];
                }
            }
            Event::PageExited => self.cancel_capture(&mut effects),
            Event::Pressed(generation) => {
                let Some((&action, grab)) =
                    self.active.iter().find(|(_, g)| g.generation == generation)
                else {
                    return effects;
                };
                if self.desired().get(&action) == Some(&grab.key)
                    && self.flight.as_ref().is_none_or(|op| op.action != action)
                    && self.last.get(&action).is_none_or(|time| {
                        now.mono.saturating_sub(*time) >= Duration::from_millis(250)
                    })
                {
                    self.last.insert(action, now.mono);
                    effects.push(Effect::Fire(action));
                }
                return effects;
            }
        }
        if self.flight.is_none() {
            self.advance(&mut effects);
        }
        effects
    }

    fn cancel_capture(&mut self, effects: &mut Vec<Effect>) {
        if self.capture.take().is_some() && self.reply.take().is_some() {
            effects.push(Effect::Finished(Err(Code::Cancelled.into())));
        }
    }

    fn reload_settings(&mut self, settings: Shortcuts) {
        self.settings = settings;
        self.pending.clear();
        self.failed.clear();
    }

    fn begin(&mut self, op: BindingOp) -> Result<(), Fault> {
        if self.reply.is_some() {
            return Err(Code::Busy.into());
        }
        match op {
            BindingOp::Begin { action } => self.capture = Some(action),
            BindingOp::Cancel => self.capture = None,
            BindingOp::Commit { mut binding } => {
                if self.capture.is_some_and(|action| action != binding.action) {
                    return Err(Code::Stale.into());
                }
                let mut next = bindings::plan(&self.settings, vec![binding.clone()])?;
                binding.keybind = bindings::key_mut(&mut next, binding.action)
                    .ok_or(Code::Invalid)?
                    .clone();
                let previous = std::mem::replace(&mut self.settings, next);
                self.edit = Some((binding, previous));
                self.capture = None;
            }
        }
        self.failed.clear();
        self.reply = Some(Ok(()));
        Ok(())
    }

    fn complete(&mut self, op: Operation, result: Result<(), Code>, effects: &mut Vec<Effect>) {
        let action = op.action;
        if let Err(code) = result {
            let committing = self
                .edit
                .as_ref()
                .is_some_and(|(b, _)| b.action == action && b.keybind == op.key);
            if op.register && !committing && self.desired().get(&action) != Some(&op.key) {
                return;
            }
            effects.push(Effect::Failed(action, code));
            if let Some((_, previous)) = self.edit.take_if(|(b, _)| b.action == action) {
                self.settings = previous;
                self.reply = Some(Err(code.into()));
                if op.register {
                    return;
                }
            }
            self.failed.insert(action, code);
            if !op.register && self.reply.is_some() {
                if let Some((_, previous)) = self.edit.take() {
                    self.settings = previous;
                }
                self.capture = None;
                self.reply = Some(Err(code.into()));
            }
        } else if op.register {
            if self.desired().get(&action) == Some(&op.key) {
                self.pending.remove(&action);
            }
            self.active.insert(
                action,
                Grab {
                    key: op.key,
                    generation: op.generation,
                },
            );
        } else {
            self.active.remove(&action);
        }
    }

    fn advance(&mut self, effects: &mut Vec<Effect>) {
        let desired = self.desired();
        let release = self
            .active
            .iter()
            .find(|(action, g)| {
                !self.failed.contains_key(action) && desired.get(action) != Some(&g.key)
            })
            .map(|(&action, g)| (action, g.key.clone(), false));
        let next = release.or_else(|| {
            desired
                .into_iter()
                .find(|(a, _)| !self.active.contains_key(a))
                .map(|(a, k)| (a, k, true))
        });
        if let Some((action, key, register)) = next {
            self.serial += 1;
            let op = Operation {
                action,
                key,
                register,
                generation: self.serial,
            };
            self.flight = Some(op.clone());
            effects.push(Effect::Apply(op));
            return;
        }
        let reloading = self.reload.is_some();
        if let Some(settings) = self.reload.take() {
            self.reload_settings(*settings);
        }
        if let Some((binding, _)) = self.edit.take() {
            if reloading && let Some(key) = bindings::key_mut(&mut self.settings, binding.action) {
                key.clone_from(&binding.keybind);
            }
            if !binding.keybind.is_empty() && !self.active.contains_key(&binding.action) {
                self.pending.insert(binding.action);
            } else {
                self.pending.remove(&binding.action);
            }
            effects.push(Effect::Save(binding));
        }
        if let Some(result) = self.reply.take() {
            effects.push(Effect::Finished(result));
        }
        if reloading {
            self.advance(effects);
        } else {
            effects.push(Effect::Idle);
        }
    }
}
