use super::{bindings, edit, model::*};
use crate::{
    ids::{Channel, player_name},
    ipc::types::Code,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Default)]
struct Reader {
    warning: bool,
}

impl Reader {
    fn valid<T>(&mut self, v: Option<T>) -> Option<T> {
        self.warning |= v.is_none();
        v
    }

    fn field<T: DeserializeOwned>(&mut self, v: &Value, key: &str, default: T) -> T {
        let Some(value) = v.get(key) else {
            return default;
        };
        self.valid(serde_json::from_value(value.clone()).ok())
            .unwrap_or(default)
    }

    fn checked<T: DeserializeOwned>(
        &mut self,
        v: &Value,
        key: &str,
        default: T,
        check: impl FnOnce(&T) -> bool,
    ) -> T {
        let Some(value) = v.get(key) else {
            return default;
        };
        self.valid(serde_json::from_value(value.clone()).ok().filter(check))
            .unwrap_or(default)
    }

    fn section<'a>(&mut self, v: &'a Value, key: &str) -> &'a Value {
        if let Some(value) = v.get(key) {
            self.warning |= !value.is_object();
            value
        } else {
            &Value::Null
        }
    }

    fn list<'a>(&mut self, v: &'a Value, key: &str) -> &'a [Value] {
        let Some(value) = v.get(key) else { return &[] };
        self.valid(value.as_array()).map_or(&[], Vec::as_slice)
    }

    fn strings(&mut self, v: &Value, key: &str) -> Vec<String> {
        self.list(v, key)
            .iter()
            .filter_map(|s| self.valid(s.as_str()).map(str::to_owned))
            .collect()
    }

    fn channels(&mut self, v: &Value, key: &str, allowed: fn(Channel) -> bool) -> Vec<Channel> {
        let mut list = self
            .list(v, key)
            .iter()
            .filter_map(|c| {
                self.valid(
                    serde_json::from_value(c.clone())
                        .ok()
                        .filter(|id| allowed(*id)),
                )
            })
            .collect();
        edit::order(&mut list);
        list
    }

    fn colors<K: Ord, V: DeserializeOwned>(
        &mut self,
        v: &Value,
        parse: impl Fn(&str) -> Option<K>,
    ) -> BTreeMap<K, V> {
        let mut colors = BTreeMap::new();
        for (key, value) in self.section(v, "colors").as_object().into_iter().flatten() {
            if let Some(key) = self.valid(parse(key))
                && let Some(color) = self.valid(serde_json::from_value(value.clone()).ok())
            {
                colors.insert(key, color);
            }
        }
        colors
    }

    fn layout(&mut self, v: &Value) -> Layout {
        let mut l = Layout {
            ignored_senders: self
                .strings(v, "ignoredSenders")
                .into_iter()
                .map(|s| crate::format::display_text(s).trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect(),
            always_show_server_stats: self.field(v, "alwaysShowServerStats", true),
            stay_open: self.field(v, "stayOpen", false),
            order: self.channels(v, "order", edit::tab),
            ..Layout::default()
        };
        l.hidden = self.channels(v, "hidden", edit::tab).into_iter().collect();
        l.default_key = self.checked(v, "defaultKey", None, |c: &Option<Channel>| {
            c.is_none_or(edit::tab)
        });
        if let Some(c) = l.default_key {
            l.hidden.remove(&c);
        }
        l.colors = self.colors(v, |key| {
            key.parse::<u8>()
                .ok()
                .filter(|n| n.to_string() == key)
                .and_then(|n| Channel::try_from(n).ok())
        });
        for token in self.strings(v, "recentEmoji") {
            if !edit::emoji(&token) {
                self.warning = true;
            } else if l.recent_emoji.len() < 16 && !l.recent_emoji.contains(&token) {
                l.recent_emoji.push(token)
            }
        }
        l
    }

    fn bounds(&mut self, v: &Value) -> Bounds {
        let b = WindowPrefs::default().bounds;
        Bounds {
            x: self.field(v, "x", None),
            y: self.field(v, "y", None),
            width: self.checked(v, "width", b.width, |n| *n > 0),
            height: self.checked(v, "height", b.height, |n| *n > 0),
        }
    }

    fn binding(&mut self, v: &Value, key: &str, default: &str) -> String {
        let Some(text) = v.get(key) else {
            return default.to_owned();
        };
        self.valid(text.as_str().and_then(bindings::canonical))
            .unwrap_or_else(|| default.to_owned())
    }

    fn shortcuts(&mut self, v: &Value) -> Shortcuts {
        let mut shortcuts = Shortcuts::default();
        let keys = self.section(v, "keybinds");
        for (action, name) in Action::ALL.into_iter().zip([
            "focus",
            "toggle",
            "settings",
            "nextChannel",
            "prevChannel",
            "clanChat",
            "goGlobal",
            "clickThrough",
        ]) {
            shortcuts.keybinds.insert(
                action,
                self.binding(keys, name, action.default_accelerator()),
            );
        }
        let presets = self.list(v, "presets");
        self.warning |= presets.len() > 8;
        for (preset, slot) in shortcuts.presets.iter_mut().zip(presets) {
            self.warning |= !slot.is_object();
            preset.keybind = self.binding(slot, "keybind", &preset.keybind);
            if let Some(look) = slot.get("look").filter(|v| !v.is_null()) {
                self.warning |= !look.is_object();
                preset.look = look.is_object().then(|| self.appearance(look));
            }
            if let Some(rect) = slot.get("bounds").filter(|v| !v.is_null()) {
                let b = self.bounds(rect);
                preset.bounds = self.valid(
                    (b.x.is_some()
                        && b.y.is_some()
                        && ["width", "height"].iter().all(|k| {
                            rect[k]
                                .as_u64()
                                .is_some_and(|n| n > 0 && n <= u64::from(u32::MAX))
                        }))
                    .then_some(b),
                );
            }
        }
        let mut seen = BTreeSet::new();
        let duplicates: Vec<_> = bindings::all(&shortcuts)
            .filter(|(_, key)| !key.is_empty() && !seen.insert(key.to_string()))
            .map(|(target, _)| target)
            .collect();
        for target in duplicates {
            self.warning = true;
            if let Some(key) = bindings::key_mut(&mut shortcuts, target) {
                key.clear();
            }
        }
        shortcuts
    }

    fn appearance(&mut self, v: &Value) -> Appearance {
        let mut a = Appearance::default();
        a.theme_id = self.field(v, "themeId", a.theme_id);
        a.font_id = self.field(v, "fontId", a.font_id);
        a.font_size = self.checked(v, "fontSize", a.font_size, |n| (9..=22).contains(n));
        a.window_opacity =
            self.checked(v, "windowOpacity", a.window_opacity, |n| edit::step(*n, 0.));
        a.text_opacity = self.checked(v, "textOpacity", a.text_opacity, |n| edit::step(*n, 0.3));
        a.scanline_intensity = self.checked(v, "scanlineIntensity", a.scanline_intensity, |n| {
            edit::step(*n, 0.)
        });
        a.show_hints = self.field(v, "showHints", a.show_hints);
        a.show_unread_dots = self.field(v, "showUnreadDots", a.show_unread_dots);
        a.show_timestamps = self.field(v, "showTimestamps", a.show_timestamps);
        a.timestamp_format = self.field(v, "timestampFormat", a.timestamp_format);
        a.mention_color = self.field(v, "mentionColor", None);
        a.colors = self.colors(v, |key| serde_json::from_value(key.into()).ok());
        a
    }

    fn read(&mut self, root: &Value) -> Settings {
        let mut s = Settings::default();
        let v = self.section(root, "setup");
        let folder = |p: &Option<PathBuf>| {
            p.as_ref()
                .is_none_or(|p| p.is_absolute() && !p.as_os_str().as_encoded_bytes().contains(&0))
        };
        s.setup.game_directory = self.checked(v, "gameDirectory", None, folder);
        s.setup.last_game_directory = self.checked(v, "lastGameDirectory", None, folder);
        if let Some(account) = v.get("activeAccount").filter(|a| !a.is_null()) {
            let source = self.field(account, "source", None);
            let id = self.field(account, "id", None);
            s.setup.active_account =
                self.valid(source.zip(id).map(|(source, id)| AccountRef { source, id }));
        }
        s.setup.onboarded = self.field(v, "onboarded", false);
        s.setup.signed_out = self.field(v, "signedOut", false);
        if let Some(names) = self.section(v, "names").as_object() {
            for (id, name) in names {
                let id = self.valid(id.parse().ok());
                let name = self.valid(name.as_str().and_then(player_name));
                s.setup.names.extend(id.zip(name));
            }
        }
        let v = self.section(root, "window");
        let bounds = self.section(v, "bounds");
        s.window.bounds = self.bounds(bounds);
        let idle = &mut s.window.idle;
        idle.fade_when_idle = self.field(v, "fadeWhenIdle", idle.fade_when_idle);
        idle.auto_hide_mode = self.field(v, "autoHideMode", idle.auto_hide_mode);
        idle.idle_collapse_seconds =
            self.checked(v, "idleCollapseSeconds", idle.idle_collapse_seconds, |n| {
                (5..=120).contains(n)
            });
        let v = self.section(root, "appearance");
        s.appearance = self.appearance(v);
        let v = self.section(root, "notifications");
        let n = &mut s.notifications;
        n.notify_keywords = edit::keywords(self.strings(v, "notifyKeywords"));
        n.message_sound = self.field(v, "messageSound", n.message_sound);
        n.message_volume =
            self.checked(v, "messageVolume", n.message_volume, |n| edit::step(*n, 0.));
        n.notification_sound = self.field(v, "notificationSound", n.notification_sound);
        n.notification_volume = self.checked(v, "notificationVolume", n.notification_volume, |n| {
            edit::step(*n, 0.)
        });
        let shortcuts = self.section(root, "shortcuts");
        s.shortcuts = self.shortcuts(shortcuts);
        let v = self.section(root, "desktop");
        let d = &mut s.desktop;
        d.auto_launch = self.field(v, "autoLaunch", None);
        d.debug_logging = self.field(v, "debugLogging", false);
        d.kde_panel_hide_in_game = self.field(v, "kdePanelHideInGame", false);
        d.cursor_lock_prompted = self.field(v, "cursorLockPrompted", false);
        if let Some(accounts) = self.section(root, "accounts").as_object() {
            for (key, value) in accounts {
                if let Some(id) = self.valid(key.parse().ok())
                    && self.valid(value.as_object()).is_some()
                {
                    s.accounts.insert(id, self.layout(value));
                }
            }
        }
        s
    }
}

pub(super) fn decode(root: &Value) -> Result<(Settings, Option<Code>, bool), Code> {
    if !root.is_object() {
        return Err(Code::Corrupt);
    }
    let version = match root.get("schemaVersion") {
        None => 0,
        Some(v) => v.as_u64().ok_or(Code::Corrupt)?,
    };
    if version > u64::from(SCHEMA_VERSION) {
        return Err(Code::Incompatible);
    }
    // Version zero lacks the stamp. Missing keys receive the v1 defaults once.
    let mut reader = Reader::default();
    let settings = reader.read(root);
    Ok((
        settings,
        reader.warning.then_some(Code::Warning),
        version == 0,
    ))
}
