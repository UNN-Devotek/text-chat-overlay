#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop {
    KwinWayland,
    Hyprland,
    OtherWayland,
    X11,
    /// Nested sessions and Steam Deck game mode. Not supported.
    Gamescope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Session {
    pub desktop: Desktop,
    pub wayland: bool,
    /// False in a session nested in Plasma.
    pub plasma: bool,
}

impl Session {
    pub fn read() -> Self {
        Self::from_variables(|name| std::env::var(name).ok())
    }

    fn from_variables(read: impl Fn(&str) -> Option<String>) -> Self {
        let value = |name| read(name).unwrap_or_default().to_ascii_lowercase();
        let desktop_name = match value("XDG_CURRENT_DESKTOP") {
            name if name.is_empty() => value("XDG_SESSION_DESKTOP"),
            name => name,
        };
        let is_desktop = |name| desktop_name.split(':').any(|part| part == name);
        let kde = is_desktop("kde") || is_desktop("plasma");
        let wayland =
            value("XDG_SESSION_TYPE") == "wayland" || !value("WAYLAND_DISPLAY").is_empty();
        let desktop = if is_desktop("gamescope") || !value("GAMESCOPE_WAYLAND_DISPLAY").is_empty() {
            Desktop::Gamescope
        } else if !value("HYPRLAND_INSTANCE_SIGNATURE").is_empty() {
            Desktop::Hyprland
        } else if !wayland {
            Desktop::X11
        } else if kde {
            Desktop::KwinWayland
        } else {
            Desktop::OtherWayland
        };
        Self {
            desktop,
            wayland,
            plasma: kde && matches!(desktop, Desktop::KwinWayland | Desktop::X11),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(variables: &[(&str, &str)]) -> Session {
        Session::from_variables(|name| {
            let found = variables.iter().find(|(key, _)| *key == name)?;
            Some(found.1.to_owned())
        })
    }

    fn desktop(variables: &[(&str, &str)]) -> Desktop {
        session(variables).desktop
    }

    #[test]
    fn a_session_nested_in_plasma_has_no_panels() {
        let kde = ("XDG_CURRENT_DESKTOP", "KDE");
        let wayland = ("WAYLAND_DISPLAY", "wayland-0");
        assert!(session(&[kde]).plasma);
        assert!(session(&[kde, wayland]).plasma);
        assert!(!session(&[kde, wayland, ("GAMESCOPE_WAYLAND_DISPLAY", "gamescope-0")]).plasma);
        assert!(!session(&[kde, wayland, ("HYPRLAND_INSTANCE_SIGNATURE", "abc")]).plasma);
    }

    #[test]
    fn selects_the_desktop_from_the_session_variables() {
        let kde = ("XDG_CURRENT_DESKTOP", "KDE");
        let wayland = ("WAYLAND_DISPLAY", "wayland-0");
        assert_eq!(desktop(&[kde, wayland]), Desktop::KwinWayland);
        assert_eq!(desktop(&[kde, ("XDG_SESSION_TYPE", "x11")]), Desktop::X11);
        assert_eq!(
            desktop(&[("XDG_CURRENT_DESKTOP", "ubuntu:GNOME"), wayland]),
            Desktop::OtherWayland
        );
        assert_eq!(
            desktop(&[wayland, ("HYPRLAND_INSTANCE_SIGNATURE", "abc")]),
            Desktop::Hyprland
        );
        assert_eq!(
            desktop(&[kde, wayland, ("GAMESCOPE_WAYLAND_DISPLAY", "gamescope-0")]),
            Desktop::Gamescope
        );
    }
}
