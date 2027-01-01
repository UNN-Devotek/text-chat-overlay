//! Types shared with `src/ipc/types.ts`. `docs/architecture/architecture.md` owns the contract.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize, de};

use crate::{
    ids::{Channel, Id, Millis},
    settings::model::{
        Accelerator, AccountRef, Appearance, BindingTarget, Bounds, ClockFormat, ColorPart, Font,
        HideMode, Idle, Layout, MessageSound, NotificationSound, Notifications, Paint, Preset, Rgb,
        Theme,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Code {
    Denied,
    Invalid,
    Stale,
    Busy,
    Closing,
    Disconnected,
    Unavailable,
    Storage,
    Cancelled,
    Conflict,
    Warning,
    Native,
    Offline,
    TooLong,
    WrongTarget,
    Unwritten,
    Uncertain,
    Usage,
    NoReplyPeer,
    NoBridge,
    NoGameRoute,
    GameNotRunning,
    NotQueueable,
    Unconfigured,
    SlowSignIn,
    RateLimited,
    Transport,
    Certificate,
    Protocol,
    ReadOnly,
    Corrupt,
    Incompatible,
    FocusDenied,
    InputGrab,
    Renewed,
    SentCommand,
    DeliveryUnconfirmed,
    MissedMessages,
    SignInFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
pub struct Fault {
    pub code: Code,
    pub owner: Option<BindingTarget>,
}

impl From<Code> for Fault {
    fn from(code: Code) -> Self {
        Self { code, owner: None }
    }
}

// Command inputs

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum AccountOp {
    Discover,
    PickFolder,
    Retry,
    RetrySave,
    SignIn,
    CancelSignIn,
    SignOut,
    ChooseRoot { index: u32 },
    SetName { name: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum BridgeModeOp {
    Check,
    TurnOn,
    TurnOff,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum PanelOp {
    OpenSettings,
    OpenAccount,
    Close,
    Finish,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub action: BindingTarget,
    pub keybind: Accelerator,
    /// The player accepted the warning for this key.
    pub accepted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum BindingOp {
    Begin { action: BindingTarget },
    Cancel,
    Commit { binding: Binding },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayoutEdit {
    pub order: Vec<Channel>,
    pub hidden: BTreeSet<Channel>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub default_key: Option<Channel>,
    #[serde(deserialize_with = "colors_by_channel")]
    pub colors: BTreeMap<Channel, Rgb>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum Change {
    ThemeId(Theme),
    FontId(Font),
    FontSize(u8),
    WindowOpacity(f32),
    TextOpacity(f32),
    ScanlineIntensity(f32),
    ShowHints(bool),
    ShowUnreadDots(bool),
    ShowTimestamps(bool),
    TimestampFormat(ClockFormat),
    #[serde(deserialize_with = "Option::deserialize")]
    MentionColor(Option<Rgb>),
    Colors(BTreeMap<ColorPart, Paint>),
    NotifyKeywords(Vec<String>),
    MessageSound(MessageSound),
    MessageVolume(f32),
    NotificationSound(NotificationSound),
    NotificationVolume(f32),
    FadeWhenIdle(bool),
    AutoHideMode(HideMode),
    IdleCollapseSeconds(u8),
    AlwaysShowServerStats(bool),
    StayOpen(bool),
    Layout(LayoutEdit),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum PreferenceOp {
    Edit { change: Change },
    ResetDefaults,
    ResetLayout,
    RetrySave,
    SavePreset { slot: u32 },
    SaveLook { slot: u32 },
    ClearPreset { slot: u32 },
    RecallPreset { slot: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum View {
    Combined,
    Inbox,
    Channel {
        #[serde(deserialize_with = "channel_with_tab")]
        id: Channel,
    },
    Whisper {
        peer: String,
    },
}

/// Serde reads numeric map keys from strings, except inside a tagged enum.
fn colors_by_channel<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<Channel, Rgb>, D::Error> {
    BTreeMap::<String, Rgb>::deserialize(deserializer)?
        .into_iter()
        .map(|(id, color)| {
            let id: u8 = id.parse().map_err(de::Error::custom)?;
            Ok((id.try_into().map_err(de::Error::custom)?, color))
        })
        .collect()
}

fn channel_with_tab<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Channel, D::Error> {
    match Channel::deserialize(deserializer)? {
        Channel::Alert | Channel::Dm => Err(de::Error::custom("channel has no tab")),
        channel => Ok(channel),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Navigation {
    Select { view: View },
    Jump { key: Id },
    Ignore { sender: String },
    Unignore { sender: String },
    Recent { emoji: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Target {
    Wiki {
        #[serde(deserialize_with = "Option::deserialize")]
        term: Option<String>,
    },
    Camp,
    #[serde(rename = "nukecodes")]
    NukeCodes,
    #[serde(rename = "serverstatus")]
    ServerStatus,
    Updates,
    #[serde(rename = "hudmodloader")]
    HudModLoader,
    #[serde(rename = "textchat")]
    TextChat,
    Register,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum LinkOp {
    Chat { key: Id, span: u32 },
    App { target: Target },
    Documents,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Route {
    Message {
        channel: Channel,
        #[serde(deserialize_with = "Option::deserialize")]
        peer: Option<String>,
    },
    /// A command that the relay handles.
    Command {
        channel: Channel,
        #[serde(deserialize_with = "Option::deserialize")]
        peer: Option<String>,
    },
    Help,
    Keybinds,
    Hide,
    Lookup {
        target: Target,
    },
    Unavailable {
        reason: Code,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftEdit {
    pub view: View,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submit {
    pub view: View,
    pub text: String,
    pub route: Route,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InputContext {
    Normal,
    Editor,
    Menu,
    Picker,
    Capture,
}

/// Visible UI in CSS pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measurement {
    pub generation: Id,
    pub width: f64,
    pub height: f64,
    pub regions: Vec<Rect>,
    pub context: InputContext,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum SurfaceOp {
    Hide,
    Minimize,
    ToggleMaximize,
    ReturnFocus,
    Expand,
    Quit,
    Collapse { height: f64 },
    Settled { generation: Id },
    Size { width: u32, height: u32 },
    StartWithSystem { enabled: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Edge {
    Drag,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
    Nw,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Gesture {
    Begin { edge: Edge },
    Move,
    End,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mark {
    ShellCommit,
    InputReady,
    RangeCommit,
    ComposerFocus,
    Sync,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Probe {
    pub mark: Mark,
    pub time: f64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub first: Option<Id>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub last: Option<Id>,
    pub count: u32,
}

// Command results

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
pub struct Draft {
    pub view: View,
    pub text: String,
    pub route: Route,
    pub used: u32,
    pub limit: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum Submission {
    Written,
    Queued,
    Help,
    Keybinds,
    Opened,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum BridgeMode {
    /// No Text Chat mod with a bridge mode has run in the game.
    NeedsMod,
    Off,
    On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum GestureMode {
    Native,
    Captured,
}

// Stream

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub build: Build,
    pub account: Account,
    pub session: Session,
    pub window: Window,
    pub preferences: Preferences,
    pub chat: Chat,
    pub bridge: Bridge,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Section {
    Build(Build),
    Account(Account),
    Session(Session),
    Window(Window),
    Preferences(Preferences),
    Chat(Chat),
    Bridge(Bridge),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Build {
    pub version: String,
    pub channel: String,
    pub platform: String,
    pub portable: bool,
    pub profiling: bool,
    /// The version of a newer release.
    pub update: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Display labels, not paths.
    pub roots: Vec<String>,
    pub selected_root: Option<String>,
    pub selected: Option<AccountRef>,
    /// The in-game name of the selected account.
    pub name: Option<String>,
    pub status: AccountStatus,
    /// The sign-in of the selected account.
    pub expiry_ms: Option<Millis>,
    /// The name to correct. Present only while the player must enter one.
    pub name_entry: Option<String>,
    pub registration_code: Option<String>,
    pub can_sign_in: bool,
    pub sign_in_failed: bool,
    pub refresh_unsaved: bool,
    pub onboarded: bool,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("selected", &self.selected)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum AccountStatus {
    None,
    SigningIn,
    Registering,
    Unreadable,
    Ready,
    Expired,
    Invalid,
    Unregistered,
    /// The relay compares a name that no source supplies.
    NameNeeded,
    SignedOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
pub struct Session {
    pub phase: Phase,
    pub problem: Option<Code>,
    pub moderator: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Stopped,
    Connecting,
    Authenticating,
    Connected,
    Backoff,
    ReauthenticationRequired,
    Unconfigured,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub running: bool,
    pub visible: bool,
    pub focused: bool,
    pub mode: WindowMode,
    pub pointer: PointerMode,
    pub panel: Panel,
    pub generation: Id,
    pub collapse_generation: Id,
    pub tray: bool,
    /// None where the package cannot start with the system.
    pub start_with_system: Option<bool>,
    pub bounds: Bounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum WindowMode {
    Expanded,
    Collapsing,
    Collapsed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum PointerMode {
    Normal,
    Manual,
    Automatic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum Panel {
    None,
    Setup,
    Account,
    Settings,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    #[serde(flatten)]
    pub idle: Idle,
    pub appearance: Appearance,
    pub notifications: Notifications,
    pub layout: Option<Layout>,
    pub presets: Vec<Preset>,
    pub keys: Vec<Key>,
    pub dirty: bool,
    pub problem: Option<Code>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
pub struct Key {
    pub action: BindingTarget,
    pub keybind: Accelerator,
    pub status: KeyStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum KeyStatus {
    Active,
    Suspended,
    Conflicting,
    Unavailable,
    Pending,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
pub struct Chat {
    pub view: View,
    pub dots: Vec<Channel>,
    pub mentions: Vec<Id>,
    pub jump: Option<Id>,
    pub unread: Vec<Id>,
    pub queued: u32,
    pub revealed: Vec<Channel>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
pub struct Bridge {
    pub status: BridgeStatus,
    pub names: Vec<String>,
    pub count: u32,
    pub sendable: Vec<Channel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum BridgeStatus {
    Waiting,
    Live,
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ChatSpan {
    Text {
        value: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        style: Option<TextStyle>,
    },
    Break,
    Link {
        label: String,
        url: String,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: Option<TextColor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum TextColor {
    /// The color that the player chose for mentions.
    Mention,
    Rgb(Rgb),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub key: Id,
    pub timestamp: Millis,
    pub channel: Channel,
    pub sender: String,
    pub tag: Option<String>,
    pub tag_color: Option<Rgb>,
    pub color: Option<Rgb>,
    pub msg_color: Option<Rgb>,
    pub peer: Option<String>,
    pub spans: Vec<ChatSpan>,
    pub mention: bool,
    pub keyword: bool,
    pub playback: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub enum Cue {
    Message,
    Notification,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UiAction {
    Focus,
    Blur,
    Wake,
    Remeasure,
    Activity,
    Sound { cue: Cue },
    Center { key: Id },
    Notice { code: Code, verb: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub account_generation: Id,
    #[serde(flatten)]
    pub body: UpdateBody,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UpdateBody {
    Snapshot {
        state: Box<State>,
        rows: Vec<Row>,
        drafts: Vec<Draft>,
    },
    State {
        change: Section,
    },
    Feed {
        remove: Vec<Id>,
        append: Vec<Row>,
    },
    Draft {
        value: Draft,
    },
    Action {
        value: UiAction,
    },
}

#[cfg(test)]
#[path = "../../../tests/overlay/ipc/types/tests.rs"]
mod tests;
