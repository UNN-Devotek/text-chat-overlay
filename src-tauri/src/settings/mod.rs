pub mod bindings;
mod edit;
mod load;
pub mod model;
mod persistence;

use crate::{
    ids::{Id, Now},
    ipc::types::{Binding, Code, Fault, Key, PreferenceOp, Preferences},
};
use model::*;
pub use persistence::{Write, file, load};
use serde_json::Value;
use std::{sync::Arc, time::Duration};

pub enum Event {
    Preference(PreferenceOp),
    Setup(Setup),
    Desktop(Desktop),
    ExpandedBounds(Bounds),
    Ignore { sender: String, ignored: bool },
    Recent(String),
    Binding(Binding),
    Finish,
    Tick,
    Flush,
    Written(Id, Result<(), Code>),
}

pub enum Effect {
    Save(Id, Write),
    Recall(Bounds),
    Rejected(Fault),
}

pub struct Store {
    current: Arc<Settings>,
    saved: Option<Arc<Settings>>,
    writing: Option<Arc<Settings>>,
    original: Arc<Value>,
    generation: Id,
    due: Option<Duration>,
    load_notice: Option<Code>,
    write_error: Option<Code>,
    blocked: bool,
}

impl Default for Store {
    fn default() -> Self {
        Self::new(Settings::default(), Value::Null, None, false)
    }
}

impl Store {
    fn new(settings: Settings, original: Value, problem: Option<Code>, migrate: bool) -> Self {
        let current = Arc::new(settings);
        Self {
            saved: (!migrate).then(|| current.clone()),
            current,
            writing: None,
            original: Arc::new(original),
            generation: Id(0),
            due: migrate.then_some(Duration::ZERO),
            load_notice: problem,
            write_error: None,
            blocked: false,
        }
    }

    fn blocked(code: Code) -> Self {
        Self {
            blocked: true,
            load_notice: Some(code),
            ..Self::default()
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.current
    }

    /// The file cannot be read or replaced. Changes are refused for this run.
    pub fn is_blocked(&self) -> bool {
        self.blocked
    }

    pub fn deadline(&self) -> Option<Duration> {
        if self.writing.is_some() {
            None
        } else {
            self.due
        }
    }

    /// Continuous edits do not hold up commands until their debounce deadline.
    pub fn settled(&self, now: Duration) -> Option<Result<(), Code>> {
        if self.writing.is_some() || self.due.is_some_and(|deadline| deadline <= now) {
            return None;
        }
        if self.blocked {
            return Some(Err(self.load_notice.unwrap_or(Code::ReadOnly)));
        }
        if self.due.is_none()
            && self.saved.as_ref() != Some(&self.current)
            && let Some(code) = self.write_error
        {
            return Some(Err(code));
        }
        Some(Ok(()))
    }

    /// The newest settings, also while an older write runs.
    pub fn unsaved(&self) -> Option<Write> {
        (!self.blocked && self.saved.as_ref() != Some(&self.current)).then(|| Write {
            settings: self.current.clone(),
            original: self.original.clone(),
        })
    }

    pub fn projection(&self, keys: Vec<Key>) -> Preferences {
        let s = self.settings();
        Preferences {
            idle: s.window.idle,
            appearance: s.appearance.clone(),
            notifications: s.notifications.clone(),
            layout: s
                .setup
                .active_account
                .filter(|_| !s.setup.signed_out)
                .map(|account| s.accounts.get(&account.id).cloned().unwrap_or_default()),
            presets: s.shortcuts.presets.to_vec(),
            keys,
            dirty: self.writing.is_some() || self.saved.as_ref() != Some(&self.current),
            problem: self.write_error.or(self.load_notice),
        }
    }

    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        let mut recalled = None;
        match event {
            Event::Written(id, result) => {
                if self.generation != id {
                    return vec![];
                }
                let Some(written) = self.writing.take() else {
                    return vec![];
                };
                match result {
                    Ok(()) => {
                        self.saved = Some(written);
                        self.write_error = None;
                    }
                    Err(code) => {
                        self.write_error = Some(code);
                    }
                }
            }
            Event::Tick => {}
            Event::Preference(PreferenceOp::RecallPreset { slot }) => {
                let preset = match preset(&self.current, slot) {
                    Ok(preset) if !preset.is_empty() => preset.clone(),
                    Ok(_) => return vec![Effect::Rejected(Code::Unavailable.into())],
                    Err(code) => return vec![Effect::Rejected(code.into())],
                };
                recalled = preset.bounds.map(Effect::Recall);
                if let Some(look) = preset.look
                    && !self.blocked
                    && look != self.current.appearance
                {
                    Arc::make_mut(&mut self.current).appearance = look;
                    self.due = Some(now.mono);
                }
            }
            _ if self.blocked => {
                return vec![Effect::Rejected(
                    self.load_notice.unwrap_or(Code::ReadOnly).into(),
                )];
            }
            Event::Flush | Event::Preference(PreferenceOp::RetrySave) => self.due = Some(now.mono),
            event => {
                let mut next = (*self.current).clone();
                let continuous = match apply(&mut next, event) {
                    Ok(continuous) => continuous,
                    Err(fault) => return vec![Effect::Rejected(fault)],
                };
                if next != *self.current {
                    self.current = Arc::new(next);
                    let delay = if continuous {
                        Duration::from_millis(400)
                    } else {
                        Duration::ZERO
                    };
                    if self.due.is_none_or(|t| t > now.mono) {
                        self.due = Some(now.mono + delay)
                    }
                }
            }
        }
        recalled.into_iter().chain(self.save_due(now)).collect()
    }

    fn save_due(&mut self, now: Now) -> Option<Effect> {
        if self.writing.is_some() || self.due.is_none_or(|t| t > now.mono) {
            return None;
        }
        self.due = None;
        let Some(write) = self.unsaved() else {
            self.write_error = None;
            return None;
        };
        self.generation.0 += 1;
        self.writing = Some(self.current.clone());
        Some(Effect::Save(self.generation, write))
    }
}

fn preset(s: &Settings, slot: u32) -> Result<&Preset, Code> {
    s.shortcuts
        .presets
        .get(slot.checked_sub(1).ok_or(Code::Invalid)? as usize)
        .ok_or(Code::Invalid)
}

fn apply(s: &mut Settings, event: Event) -> Result<bool, Fault> {
    match event {
        Event::Preference(op) => match op {
            PreferenceOp::Edit { change } => return Ok(edit::change(s, change)?),
            PreferenceOp::ResetDefaults => {
                s.appearance = Appearance::default();
                s.notifications = Notifications::default();
                s.window.idle = WindowPrefs::default().idle;
                s.shortcuts = Shortcuts::default();
            }
            PreferenceOp::ResetLayout => {
                let layout = edit::layout(s)?;
                layout.order.clear();
                layout.hidden.clear();
                layout.default_key = None;
            }
            PreferenceOp::SavePreset { slot } => {
                preset(s, slot)?;
                let b = s.window.bounds;
                if b.x.is_none() || b.y.is_none() {
                    return Err(Code::Unavailable.into());
                }
                s.shortcuts.presets[slot as usize - 1].bounds = Some(b);
            }
            PreferenceOp::SaveLook { slot } => {
                preset(s, slot)?;
                s.shortcuts.presets[slot as usize - 1].look = Some(s.appearance.clone());
            }
            PreferenceOp::ClearPreset { slot } => {
                preset(s, slot)?;
                let preset = &mut s.shortcuts.presets[slot as usize - 1];
                (preset.bounds, preset.look) = (None, None);
            }
            _ => return Err(Code::Invalid.into()),
        },
        Event::Setup(setup) => {
            let mut folders = setup
                .game_directory
                .iter()
                .chain(&setup.last_game_directory);
            if folders.any(|p| {
                !p.is_absolute()
                    || p.to_str().is_none()
                    || p.as_os_str().as_encoded_bytes().contains(&0)
            }) || (setup.onboarded && !s.setup.onboarded)
            {
                return Err(Code::Invalid.into());
            }
            s.setup = setup;
        }
        Event::Desktop(desktop) => s.desktop = desktop,
        Event::ExpandedBounds(b) if b.width > 0 && b.height > 0 => {
            s.window.bounds = b;
            return Ok(true);
        }
        Event::Ignore { sender, ignored } => {
            let name = crate::format::display_text(sender);
            let name = name.trim();
            if name.is_empty() {
                return Err(Code::Invalid.into());
            }
            let names = &mut edit::layout(s)?.ignored_senders;
            if ignored {
                names.insert(name.to_owned());
            } else {
                names.remove(name);
            }
        }
        Event::Recent(token) if edit::emoji(&token) => {
            let recent = &mut edit::layout(s)?.recent_emoji;
            recent.retain(|s| s != &token);
            recent.insert(0, token);
            recent.truncate(16);
        }
        Event::Binding(binding) => s.shortcuts = bindings::plan(&s.shortcuts, vec![binding])?,
        Event::Finish if !s.setup.signed_out => {
            s.setup.onboarded = true;
        }
        _ => return Err(Code::Invalid.into()),
    }
    Ok(false)
}

#[cfg(test)]
#[path = "../../../tests/overlay/settings/tests.rs"]
mod tests;
