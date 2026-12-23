mod accelerator;
#[cfg(feature = "desktop")]
pub mod native;
#[cfg(test)]
mod tests;

use crate::{
    ids::Now,
    ipc::types::{Binding, BindingOp, Code, Fault, Key, KeyStatus},
    settings::model::{Action, BindingTarget, Shortcuts},
};
use accelerator::bindings;
pub use accelerator::{normalize, validate};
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
    Completed(u64, Result<(), Code>),
    Input { generation: u64, pressed: bool },
    Shutdown,
}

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
    held: bool,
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
    serial: u64,
    flight: Option<Operation>,
    closing: bool,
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
            && self.settings.presets[usize::from(slot - 1)]
                .bounds
                .is_none()
        {
            return false;
        }
        match self.availability.foreground {
            Foreground::Game => true,
            Foreground::Overlay => {
                key.len() != 1 && key != "Space" && !self.availability.reserved.contains(&action)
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
        let mut seen = BTreeSet::new();
        bindings(&self.settings)
            .map(|(action, raw)| {
                let parsed = normalize(raw);
                let valid = parsed.is_ok();
                let keybind = parsed.unwrap_or_default();
                let status = if !valid {
                    KeyStatus::Unavailable
                } else if !keybind.is_empty() && !seen.insert(keybind.clone()) {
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
                self.reply = None;
            }
            Event::Availability(next) => {
                if self.availability != next {
                    self.failed.clear();
                }
                self.availability = next;
            }
            Event::Reload(settings) => {
                if self.reply.is_some() {
                    return vec![Effect::Finished(Err(Code::Busy.into()))];
                }
                self.settings = *settings;
                self.capture = None;
                self.pending.clear();
                self.failed.clear();
            }
            Event::Binding(op) => {
                if let Err(error) = self.begin(op) {
                    return vec![Effect::Finished(Err(error))];
                }
            }
            Event::Input {
                generation,
                pressed,
            } => {
                let Some((&action, grab)) = self
                    .active
                    .iter_mut()
                    .find(|(_, g)| g.generation == generation)
                else {
                    return effects;
                };
                if std::mem::replace(&mut grab.held, pressed) || !pressed {
                    return effects;
                }
                let key = grab.key.clone();
                if self.desired().get(&action) == Some(&key)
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
                binding.keybind = validate(&self.settings, &binding)?;
                let previous = self.settings.clone();
                match binding.action {
                    BindingTarget::Action(a) => {
                        self.settings.keybinds.insert(a, binding.keybind.clone());
                    }
                    BindingTarget::Preset(i @ 1..=8) => {
                        self.settings.presets[usize::from(i - 1)].keybind = binding.keybind.clone()
                    }
                    _ => return Err(Code::Invalid.into()),
                }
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
            if op.register && self.desired().get(&action) != Some(&op.key) {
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
                    held: false,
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
        if let Some((binding, _)) = self.edit.take() {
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
        effects.push(Effect::Idle);
    }
}
