//! Persisted preferences. The file, the validation of saved values and the ranges follow
//! `docs/settings/settings-reference.md`.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::PathBuf,
    str::FromStr,
};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::ids::{Channel, PlayerId};

/// Canonical text such as `Shift+F1`. Empty means unbound.
pub type Accelerator = String;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub schema_version: u32,
    pub setup: Setup,
    pub window: WindowPrefs,
    pub appearance: Appearance,
    pub notifications: Notifications,
    pub shortcuts: Shortcuts,
    pub desktop: Desktop,
    pub accounts: BTreeMap<PlayerId, Layout>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            setup: Setup::default(),
            window: WindowPrefs::default(),
            appearance: Appearance::default(),
            notifications: Notifications::default(),
            shortcuts: Shortcuts::default(),
            desktop: Desktop::default(),
            accounts: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// None without an active account, and for one that still has the defaults.
    pub fn layout(&self) -> Option<&Layout> {
        self.setup
            .active_account
            .filter(|_| !self.setup.signed_out)
            .and_then(|account| self.accounts.get(&account.id))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub game_directory: Option<PathBuf>,
    pub last_game_directory: Option<PathBuf>,
    pub active_account: Option<AccountRef>,
    pub onboarded: bool,
    pub signed_out: bool,
    /// In-game names for the sign-in of mod accounts.
    pub names: BTreeMap<PlayerId, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Service,
    Mod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountRef {
    pub source: Source,
    pub id: PlayerId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPrefs {
    pub bounds: Bounds,
    #[serde(flatten)]
    pub idle: Idle,
}

impl Default for WindowPrefs {
    fn default() -> Self {
        Self {
            bounds: Bounds {
                x: None,
                y: None,
                width: 520,
                height: 500,
            },
            idle: Idle {
                fade_when_idle: false,
                auto_hide_mode: HideMode::Tabs,
                idle_collapse_seconds: 25,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Idle {
    pub fade_when_idle: bool,
    pub auto_hide_mode: HideMode,
    pub idle_collapse_seconds: u8,
}

/// Desktop logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bounds {
    #[serde(deserialize_with = "Option::deserialize")]
    pub x: Option<i32>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub y: Option<i32>,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HideMode {
    Tabs,
    Full,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Appearance {
    pub theme_id: Theme,
    pub font_id: Font,
    pub font_size: u8,
    pub window_opacity: f32,
    pub text_opacity: f32,
    pub scanline_intensity: f32,
    pub show_hints: bool,
    pub show_unread_dots: bool,
    pub show_timestamps: bool,
    pub timestamp_format: ClockFormat,
    /// None follows the theme.
    pub mention_color: Option<Rgb>,
    /// A part without an entry follows the theme.
    pub colors: BTreeMap<ColorPart, Paint>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme_id: Theme::Fo76Wasteland,
            font_id: Font::Theme,
            font_size: 14,
            window_opacity: 0.9,
            text_opacity: 1.0,
            scanline_intensity: 0.08,
            show_hints: true,
            show_unread_dots: true,
            show_timestamps: true,
            timestamp_format: ClockFormat::H12,
            mention_color: None,
            colors: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorPart {
    OwnName,
    OtherNames,
    Timestamps,
    MessageText,
    InputText,
    InputLine,
    HelpText,
    InputIcons,
    UnreadDots,
    Badges,
    Tabs,
    SelectedTab,
    Frame,
    Lines,
    Background,
    Accent,
    PopupBackground,
    PopupText,
    PopupAccent,
    PopupFrame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    Fo76Wasteland,
    TextChat,
    Chevrons,
    Shadows,
    VaultTecGreen,
    Amber,
    White,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Font {
    Theme,
    System,
    Arial,
    Verdana,
    Mono,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockFormat {
    #[serde(rename = "12h")]
    H12,
    #[serde(rename = "24h")]
    H24,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MessageSound {
    None,
    TerminalKey,
    TerminalScroll,
    TypewriterKey,
    MenuTick,
    RelaySwitch,
    BottleCap,
    GeigerTicks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationSound {
    None,
    TerminalConfirm,
    TerminalAlert,
    Teletype,
    BottleCaps,
    GeigerBurst,
    RadioTune,
    BrassBell,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Notifications {
    pub notify_keywords: Vec<String>,
    pub message_sound: MessageSound,
    pub message_volume: f32,
    pub notification_sound: NotificationSound,
    pub notification_volume: f32,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            notify_keywords: Vec::new(),
            message_sound: MessageSound::None,
            message_volume: 0.5,
            notification_sound: NotificationSound::TerminalConfirm,
            notification_volume: 0.2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shortcuts {
    pub keybinds: BTreeMap<Action, Accelerator>,
    pub presets: [Preset; 8],
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            keybinds: Action::ALL
                .into_iter()
                .map(|action| (action, action.default_accelerator().into()))
                .collect(),
            presets: std::array::from_fn(|index| Preset {
                keybind: format!("Shift+F{}", index + 1),
                bounds: None,
                look: None,
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub keybind: Accelerator,
    pub bounds: Option<Bounds>,
    pub look: Option<Appearance>,
}

impl Preset {
    pub fn is_empty(&self) -> bool {
        self.bounds.is_none() && self.look.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Focus,
    Toggle,
    Settings,
    NextChannel,
    PrevChannel,
    ClanChat,
    GoGlobal,
    ClickThrough,
}

impl Action {
    pub const ALL: [Self; 8] = [
        Self::Focus,
        Self::Toggle,
        Self::Settings,
        Self::NextChannel,
        Self::PrevChannel,
        Self::ClanChat,
        Self::GoGlobal,
        Self::ClickThrough,
    ];

    pub const fn default_accelerator(self) -> &'static str {
        match self {
            Self::Focus => "Insert",
            Self::Toggle => "Delete",
            Self::Settings => "Home",
            Self::NextChannel => "PageDown",
            Self::PrevChannel => "PageUp",
            Self::ClanChat | Self::GoGlobal => "",
            Self::ClickThrough => "End",
        }
    }
}

/// Owner of a binding. Preset slots run from 1 through 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BindingTarget {
    Action(Action),
    Preset(u8),
}

impl Serialize for BindingTarget {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Action(action) => action.serialize(serializer),
            Self::Preset(slot) => serializer.collect_str(&format_args!("preset{slot}")),
        }
    }
}

impl<'de> Deserialize<'de> for BindingTarget {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        match name.strip_prefix("preset").map(str::as_bytes) {
            Some([slot @ b'1'..=b'8']) => Ok(Self::Preset(slot - b'0')),
            _ => Action::deserialize(de::value::StringDeserializer::new(name)).map(Self::Action),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Desktop {
    pub auto_launch: Option<bool>,
    pub debug_logging: bool,
    pub kde_panel_hide_in_game: bool,
    pub cursor_lock_prompted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub ignored_senders: BTreeSet<String>,
    pub always_show_server_stats: bool,
    pub stay_open: bool,
    pub order: Vec<Channel>,
    pub hidden: BTreeSet<Channel>,
    /// None opens the feed of all channels.
    pub default_key: Option<Channel>,
    pub colors: BTreeMap<Channel, Rgb>,
    pub recent_emoji: Vec<String>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            ignored_senders: BTreeSet::new(),
            always_show_server_stats: true,
            stay_open: false,
            order: Vec::new(),
            hidden: BTreeSet::new(),
            default_key: None,
            colors: BTreeMap::new(),
            recent_emoji: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u32);

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:06X}", self.0)
    }
}

impl FromStr for Rgb {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits = text.strip_prefix('#').unwrap_or(text);
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("expected six hexadecimal digits");
        }
        u32::from_str_radix(digits, 16)
            .map(Self)
            .map_err(|_| "expected six hexadecimal digits")
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(de::Error::custom)
    }
}

/// One color, or two to six for a gradient.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Paint {
    Solid(Rgb),
    Gradient(Stops),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Rgb>")]
pub struct Stops(Vec<Rgb>);

impl TryFrom<Vec<Rgb>> for Stops {
    type Error = &'static str;

    fn try_from(colors: Vec<Rgb>) -> Result<Self, Self::Error> {
        match colors.len() {
            2..=6 => Ok(Self(colors)),
            _ => Err("expected two to six colors"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_accept_only_six_digits() {
        assert_eq!("4a9fe0".parse(), Ok(Rgb(0x4A_9F_E0)));
        assert_eq!(Rgb(0x00_00_0F).to_string(), "#00000F");
        for bad in ["", "#fff", "#+12345", "##12345", "#1234567", "red"] {
            assert!(bad.parse::<Rgb>().is_err(), "{bad}");
        }
    }

    #[test]
    fn binding_targets_cover_actions_and_eight_presets() {
        for (text, target) in [
            ("\"focus\"", BindingTarget::Action(Action::Focus)),
            ("\"preset8\"", BindingTarget::Preset(8)),
        ] {
            assert_eq!(serde_json::to_string(&target).unwrap(), text);
            assert_eq!(serde_json::from_str::<BindingTarget>(text).unwrap(), target);
        }
        for bad in ["\"preset0\"", "\"preset9\"", "\"preset10\"", "\"other\""] {
            assert!(serde_json::from_str::<BindingTarget>(bad).is_err(), "{bad}");
        }
    }
}
