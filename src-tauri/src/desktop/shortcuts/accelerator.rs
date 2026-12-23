use super::*;

const NAMED: &[&str] = &[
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

pub fn validate(settings: &Shortcuts, binding: &Binding) -> Result<String, Fault> {
    let key = normalize(&binding.keybind)?;
    if !key.is_empty() {
        for (owner, current) in bindings(settings) {
            if owner != binding.action && normalize(current).as_ref() == Ok(&key) {
                return Err(Fault {
                    code: Code::Conflict,
                    owner: Some(owner),
                });
            }
        }
        if !binding.accepted
            && matches!(
                key.as_str(),
                "Tab" | "Space" | "E" | "R" | "Q" | "F" | "C" | "V" | "T" | "W" | "A" | "S" | "D"
            )
        {
            return Err(Code::Warning.into());
        }
    }
    Ok(key)
}

pub(super) fn bindings(settings: &Shortcuts) -> impl Iterator<Item = (BindingTarget, &str)> {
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
