// docs/architecture/architecture.md owns this contract.
export type Id = string
export type Code =
  | "denied" | "invalid" | "stale" | "busy" | "closing" | "disconnected"
  | "unavailable" | "storage" | "cancelled" | "conflict" | "warning" | "native"
  | "offline" | "tooLong" | "wrongTarget" | "unwritten" | "uncertain"
  | "usage" | "noReplyPeer" | "noBridge" | "noGameRoute" | "gameNotRunning" | "notQueueable"
  | "unconfigured" | "slowSignIn" | "rateLimited" | "transport" | "certificate"
  | "protocol" | "readOnly" | "corrupt" | "incompatible"
  | "focusDenied" | "inputGrab" | "renewed" | "sentCommand" | "deliveryUnconfirmed"
  | "missedMessages" | "signInFailed"
export type Fault = {code: Code, owner: BindingTarget | null}
export type AccountRef = {source: "service" | "mod", id: Id}
export type AccountOp =
  | {kind: "discover" | "pickFolder" | "retry" | "retrySave" | "signIn" | "cancelSignIn" | "signOut"}
  | {kind: "chooseRoot", index: number}
  | {kind: "setName", name: string}
export type BridgeModeOp = {kind: "check" | "turnOn" | "turnOff"}
export type BridgeMode = "needsMod" | "off" | "on"
export type PanelOp = {kind: "openSettings" | "openAccount" | "close" | "finish"}
export type Action = "focus" | "toggle" | "settings" | "nextChannel" | "prevChannel"
  | "clanChat" | "goGlobal" | "clickThrough"
export type BindingTarget = Action | "preset1" | "preset2" | "preset3" | "preset4"
  | "preset5" | "preset6" | "preset7" | "preset8"
export type Accelerator = string
export type Binding = {action: BindingTarget, keybind: Accelerator, accepted: boolean}
export type BindingOp = {kind: "begin", action: BindingTarget} | {kind: "cancel"}
  | {kind: "commit", binding: Binding}
export type Key = {action: BindingTarget, keybind: Accelerator,
  status: "active" | "suspended" | "conflicting" | "unavailable" | "pending"}
export type Bounds = {x: number | null, y: number | null, width: number, height: number}
export type Preset = {keybind: Accelerator, bounds: Bounds | null, look: Appearance | null}
/** One color, or the colors of a gradient. */
export type Paint = string | string[]
export type ColorPart = "ownName" | "otherNames" | "timestamps" | "messageText" | "inputText" | "inputLine" | "inputIcons" | "helpText"
  | "tabs" | "selectedTab" | "unreadDots" | "badges"
  | "frame" | "lines" | "background" | "accent"
  | "popupBackground" | "popupText" | "popupAccent" | "popupFrame"
export type Appearance = {
  themeId: "fo76-wasteland" | "text-chat" | "chevrons" | "shadows" | "vault-tec-green" | "amber" | "white"
  fontId: "theme" | "system" | "arial" | "verdana" | "mono"
  fontSize: number, windowOpacity: number, textOpacity: number, scanlineIntensity: number
  showHints: boolean, showUnreadDots: boolean, showTimestamps: boolean, timestampFormat: "12h" | "24h"
  mentionColor: string | null, colors: Partial<Record<ColorPart, Paint>>
}
export type MessageSound = "none" | "terminal-key" | "terminal-scroll" | "typewriter-key" | "menu-tick" | "relay-switch" | "bottle-cap" | "geiger-ticks"
export type NotificationSound = "none" | "terminal-confirm" | "terminal-alert" | "teletype" | "bottle-caps" | "geiger-burst" | "radio-tune" | "brass-bell"
export type Notifications = {
  notifyKeywords: string[], messageSound: MessageSound, messageVolume: number
  notificationSound: NotificationSound, notificationVolume: number
}
export type LayoutEdit = {order: number[], hidden: number[],
  defaultKey: number | null, colors: Record<string, string>}
export type Layout = LayoutEdit & {ignoredSenders: string[], alwaysShowServerStats: boolean, stayOpen: boolean, recentEmoji: string[]}
export type Idle = {fadeWhenIdle: boolean, autoHideMode: "tabs" | "full", idleCollapseSeconds: number}
export type Replacement<T> = {[K in keyof T]: {kind: K, value: T[K]}}[keyof T]
export type Change = Replacement<Appearance & Notifications & Idle & {alwaysShowServerStats: boolean, stayOpen: boolean, layout: LayoutEdit}>
export type PreferenceOp = {kind: "edit", change: Change}
  | {kind: "resetDefaults" | "resetLayout" | "retrySave"}
  | {kind: "savePreset" | "saveLook" | "clearPreset" | "recallPreset", slot: number}

export type View = {kind: "combined"} | {kind: "inbox"} | {kind: "channel", id: 0 | 1 | 3 | 4 | 5 | 6 | 7}
  | {kind: "whisper", peer: string}
export type Navigation = {kind: "select", view: View} | {kind: "jump", key: Id}
  | {kind: "ignore" | "unignore", sender: string} | {kind: "recent", emoji: string}
export type Target = {kind: "wiki", term: string | null}
  | {kind: "camp" | "nukecodes" | "serverstatus" | "updates" | "hudmodloader" | "textchat" | "register"}
export type LinkOp = {kind: "chat", key: Id, span: number} | {kind: "app", target: Target} | {kind: "documents"}
export type Route = {kind: "message" | "command", channel: number, peer: string | null}
  | {kind: "help" | "keybinds" | "hide"} | {kind: "lookup", target: Target}
  | {kind: "unavailable", reason: Code}
export type Draft = {view: View, text: string, route: Route, used: number, limit: number | null}
export type Submission = "written" | "queued" | "help" | "keybinds" | "opened" | "hidden"
export type Rect = {x: number, y: number, width: number, height: number}
export type Measurement = {generation: Id, width: number, height: number, regions: Rect[],
  context: "normal" | "editor" | "menu" | "picker" | "capture"}
export type SurfaceOp = {kind: "hide" | "minimize" | "toggleMaximize" | "returnFocus" | "expand" | "quit"}
  | {kind: "collapse", height: number} | {kind: "settled", generation: Id}
  | {kind: "size", width: number, height: number} | {kind: "startWithSystem", enabled: boolean}
export type Gesture = {kind: "begin", edge: "drag" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "nw"}
  | {kind: "move" | "end" | "cancel"}
export type Probe = {mark: "shellCommit" | "inputReady" | "rangeCommit" | "composerFocus" | "sync",
  time: number, first: Id | null, last: Id | null, count: number}

export type State = {
  build: {version: string, channel: "dev" | "prod", platform: "windows" | "linux",
    portable: boolean, profiling: boolean, update: string | null}
  account: {roots: string[], selectedRoot: string | null,
    selected: AccountRef | null, name: string | null, status: "none" | "signingIn" | "unreadable" | "ready" | "expired"
      | "invalid" | "unregistered" | "nameNeeded" | "signedOut" | "registering", expiryMs: string | null,
    nameEntry: string | null, registrationCode: string | null, canSignIn: boolean, signInFailed: boolean,
    refreshUnsaved: boolean, onboarded: boolean}
  session: {phase: "stopped" | "connecting" | "authenticating" | "connected" | "backoff"
    | "reauthenticationRequired" | "unconfigured", problem: Code | null, moderator: boolean}
  window: {running: boolean, visible: boolean, focused: boolean,
    mode: "expanded" | "collapsing" | "collapsed",
    pointer: "normal" | "manual" | "automatic", panel: "none" | "setup" | "account" | "settings",
    generation: Id, collapseGeneration: Id, tray: boolean, startWithSystem: boolean | null, bounds: Bounds}
  preferences: Idle & {appearance: Appearance, notifications: Notifications,
    layout: Layout | null, presets: Preset[], keys: Key[], dirty: boolean, problem: Code | null}
  chat: {view: View, dots: number[], mentions: Id[], jump: Id | null, unread: Id[], queued: number, revealed: number[]}
  bridge: {status: "waiting" | "live" | "expired", names: string[], count: number, sendable: number[]}
}
export type Section = Replacement<State>
export type ChatSpan = {kind: "text", value: string, style?: TextStyle} | {kind: "break"}
  | {kind: "link", label: string, url: string}
export type TextStyle = {bold: boolean, italic: boolean, underline: boolean,
  color: "mention" | {rgb: string} | null}
export type Row = {key: Id, timestamp: Id, channel: number, sender: string, tag: string | null,
  tagColor: string | null, color: string | null, msgColor: string | null, peer: string | null, spans: ChatSpan[],
  mention: boolean, keyword: boolean, playback: boolean}
export type UiAction = {kind: "focus" | "blur" | "wake" | "remeasure" | "activity"}
  | {kind: "sound", cue: "message" | "notification"}
  | {kind: "center", key: Id} | {kind: "notice", code: Code, verb: string | null}
export type Update = {accountGeneration: Id} & (
  | {kind: "snapshot", state: State, rows: Row[], drafts: Draft[]}
  | {kind: "state", change: Section}
  | {kind: "feed", remove: Id[], append: Row[]}
  | {kind: "draft", value: Draft}
  | {kind: "action", value: UiAction}
)

export type DraftEdit = {view: View, text: string}
export type Submit = {view: View, text: string, route: Route}
export type GestureMode = "native" | "captured"

export type Commands = {
  account: [AccountOp, null]
  bridge_mode: [BridgeModeOp, BridgeMode]
  panel: [PanelOp, null]
  preferences: [PreferenceOp, null]
  binding: [BindingOp, null]
  navigate: [Navigation, null]
  draft: [DraftEdit, Draft]
  submit: [Submit, Submission]
  surface: [SurfaceOp, Bounds | null]
  layout: [Measurement, null]
  gesture: [Gesture, GestureMode | null]
  open_link: [LinkOp, null]
  probe: [Probe, number]
}
export type Command = keyof Commands
