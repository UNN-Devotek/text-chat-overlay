use super::model::*;
use crate::ipc::types::{Binding, Code, Fault};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const NAMED: &[&str] = &[
    "Space",
    "Return",
    "Tab",
    "Backspace",
    "Insert",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Left",
    "Right",
    "Up",
    "Down",
    "PrintScreen",
    "Numpad0",
    "Numpad1",
    "Numpad2",
    "Numpad3",
    "Numpad4",
    "Numpad5",
    "Numpad6",
    "Numpad7",
    "Numpad8",
    "Numpad9",
    "NumpadAdd",
    "NumpadSubtract",
    "NumpadMultiply",
    "NumpadDivide",
    "NumpadDecimal",
    "NumpadEnter",
];

pub fn normalize(input: &str) -> Result<String, Fault> {
    if input.is_empty() {
        return Ok(String::new());
    }
    let mut rest = input;
    let mut modifiers = [false; 3];
    while rest != "+" {
        let Some((part, tail)) = rest.split_once('+') else {
            break;
        };
        let index = match part.to_ascii_lowercase().as_str() {
            "commandorcontrol" | "ctrl" | "control" | "meta" => 0,
            "alt" => 1,
            "shift" => 2,
            _ => return Err(Code::Invalid.into()),
        };
        modifiers[index] = true;
        rest = tail;
    }
    let mut key = rest.to_ascii_uppercase();
    if key.len() == 1 && key.as_bytes()[0].is_ascii_graphic() {
        // Shifted punctuation and the corresponding physical key share a grab.
        if let Some(index) = r#"~!@#$%^&*()_+{}|:"<>?"#.find(&key) {
            key = (b"`1234567890-=[]\\;',./"[index] as char).to_string();
            modifiers[2] = true;
        }
    } else if !matches!(
        key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()),
        Some(1..=24)
    ) || key.len() > 3
        || key.starts_with("F0")
    {
        key = match key.as_str() {
            " " => "Space",
            "ENTER" => "Return",
            "ARROWLEFT" => "Left",
            "ARROWRIGHT" => "Right",
            "ARROWUP" => "Up",
            "ARROWDOWN" => "Down",
            _ => NAMED
                .iter()
                .copied()
                .find(|name| name.eq_ignore_ascii_case(&key))
                .ok_or(Code::Invalid)?,
        }
        .to_owned();
    }
    let mut result = String::new();
    for (on, prefix) in modifiers
        .into_iter()
        .zip(["CommandOrControl+", "Alt+", "Shift+"])
    {
        if on {
            result.push_str(prefix);
        }
    }
    result.push_str(&key);
    Ok(result)
}

pub fn canonical(text: &str) -> Option<String> {
    normalize(text).ok()
}

pub fn all(settings: &Shortcuts) -> impl Iterator<Item = (BindingTarget, &str)> {
    Action::ALL
        .into_iter()
        .map(|a| {
            (
                BindingTarget::Action(a),
                settings
                    .keybinds
                    .get(&a)
                    .map_or(a.default_accelerator(), String::as_str),
            )
        })
        .chain(
            settings
                .presets
                .iter()
                .enumerate()
                .map(|(i, p)| (BindingTarget::Preset(i as u8 + 1), p.keybind.as_str())),
        )
}

pub(crate) fn key_mut(s: &mut Shortcuts, target: BindingTarget) -> Option<&mut String> {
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
    for (action, key, duplicate) in checked(&next) {
        key?;
        if let Some(first) = duplicate {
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

pub(crate) fn checked(
    settings: &Shortcuts,
) -> impl Iterator<Item = (BindingTarget, Result<String, Fault>, Option<BindingTarget>)> {
    let mut owners = BTreeMap::new();
    all(settings).map(move |(action, raw)| {
        let key = normalize(raw);
        let duplicate = key
            .as_ref()
            .ok()
            .filter(|key| !key.is_empty())
            .and_then(|key| owners.insert(key.clone(), action));
        (action, key, duplicate)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_aliases_share_one_owner() {
        let mut keys = Shortcuts::default();
        keys.keybinds.insert(Action::Focus, "Alt++".into());
        let binding = Binding {
            action: BindingTarget::Action(Action::Toggle),
            keybind: "Alt+Shift+=".into(),
            accepted: false,
        };
        assert_eq!(
            plan(&keys, vec![binding]).unwrap_err().owner,
            Some(BindingTarget::Action(Action::Focus))
        );
        assert_eq!(canonical("Ctrl+F1").as_deref(), Some("CommandOrControl+F1"));
    }

    #[test]
    fn invalid_saved_keys_use_defaults_but_clears_survive() {
        let (settings,warning,_)=crate::settings::load::decode(&serde_json::json!({
            "shortcuts":{"keybinds":{"focus":"Escape","toggle":"","settings":"Ctrl+F1"},"presets":[{"keybind":5}]}
        })).unwrap();
        assert_eq!(warning, Some(Code::Warning));
        assert_eq!(settings.shortcuts.keybinds[&Action::Focus], "Insert");
        assert_eq!(settings.shortcuts.keybinds[&Action::Toggle], "");
        assert_eq!(
            settings.shortcuts.keybinds[&Action::Settings],
            "CommandOrControl+F1"
        );
        assert_eq!(settings.shortcuts.presets[0].keybind, "Shift+F1");
    }
}
