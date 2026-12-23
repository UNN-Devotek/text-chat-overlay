use super::model::*;
use crate::ipc::types::{Binding, Code, Fault};
use std::collections::{BTreeMap, BTreeSet};

pub fn canonical(text: &str) -> Option<String> {
    if text.is_empty() {
        return Some(String::new());
    }
    let mut key = text;
    let mut prefix = String::new();
    for modifier in ["CommandOrControl+", "Alt+", "Shift+"] {
        if let Some(rest) = key.strip_prefix(modifier) {
            prefix.push_str(modifier);
            key = rest;
        }
    }
    if key.len() == 1 && key.as_bytes()[0].is_ascii_graphic() {
        prefix.push_str(&key.to_ascii_uppercase());
    } else if matches!(
        key,
        "Space"
            | "Return"
            | "Tab"
            | "Backspace"
            | "Delete"
            | "Insert"
            | "Home"
            | "End"
            | "PageUp"
            | "PageDown"
            | "Left"
            | "Right"
            | "Up"
            | "Down"
            | "PrintScreen"
    ) || key
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n) && key == format!("F{n}"))
    {
        prefix.push_str(key);
    } else {
        return None;
    }
    Some(prefix)
}

pub fn all(s: &Shortcuts) -> impl Iterator<Item = (BindingTarget, &str)> {
    s.keybinds
        .iter()
        .map(|(&action, key)| (BindingTarget::Action(action), key.as_str()))
        .chain(
            s.presets
                .iter()
                .enumerate()
                .map(|(i, p)| (BindingTarget::Preset(i as u8 + 1), p.keybind.as_str())),
        )
}

pub(super) fn key_mut(s: &mut Shortcuts, target: BindingTarget) -> Option<&mut String> {
    match target {
        BindingTarget::Action(action) => s.keybinds.get_mut(&action),
        BindingTarget::Preset(slot) => s
            .presets
            .get_mut(usize::from(slot.checked_sub(1)?))
            .map(|p| &mut p.keybind),
    }
}

pub fn plan(current: &Shortcuts, bindings: Vec<Binding>) -> Result<Shortcuts, Fault> {
    let mut next = current.clone();
    let mut changed = BTreeSet::new();
    for binding in bindings {
        if !changed.insert(binding.action) {
            return Err(Code::Invalid.into());
        }
        let key = canonical(&binding.keybind).ok_or(Code::Invalid)?;
        if !binding.accepted
            && matches!(
                key.as_str(),
                "Tab" | "Space" | "E" | "R" | "Q" | "F" | "C" | "V" | "T" | "W" | "A" | "S" | "D"
            )
        {
            return Err(Code::Warning.into());
        }
        *key_mut(&mut next, binding.action).ok_or(Code::Invalid)? = key;
    }
    let mut owners = BTreeMap::new();
    for (action, key) in all(&next) {
        if !key.is_empty()
            && let Some(first) = owners.insert(key, action)
        {
            let owner = if changed.contains(&first) {
                action
            } else {
                first
            };
            return Err(Fault {
                code: Code::Conflict,
                owner: Some(owner),
            });
        }
    }
    Ok(next)
}
