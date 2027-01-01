import type {
  BridgeMode, Change, Code, Command, Commands, Draft, Fault, GestureMode, Row, State, Submission, Update, View,
} from '../../../src/ipc/types'

const bounds = { x: -1200, y: 60, width: 520, height: 500 }
const layoutEdit = {
  order: [3, 1, 6], hidden: [6], defaultKey: 1, colors: { 1: '#C8A840' },
}
const views: View[] = [
  { kind: 'combined' }, { kind: 'inbox' }, { kind: 'channel', id: 1 }, { kind: 'whisper', peer: 'Player B' },
]
const changes: Change[] = [
  { kind: 'themeId', value: 'vault-tec-green' },
  { kind: 'themeId', value: 'chevrons' },
  { kind: 'themeId', value: 'shadows' },
  { kind: 'fontId', value: 'mono' },
  { kind: 'fontSize', value: 16 },
  { kind: 'windowOpacity', value: 0.9 },
  { kind: 'textOpacity', value: 0.5 },
  { kind: 'scanlineIntensity', value: 0.08 },
  { kind: 'showHints', value: false },
  { kind: 'showUnreadDots', value: true },
  { kind: 'showTimestamps', value: true },
  { kind: 'timestampFormat', value: '24h' },
  { kind: 'mentionColor', value: '#4A9FE0' },
  { kind: 'mentionColor', value: null },
  { kind: 'colors', value: { ownName: '#4A9FE0', inputLine: '#E22016', inputIcons: '#7BCCE5', unreadDots: '#50C878', badges: '#E22016', helpText: ['#7BCCE5', '#F4AEC8'], lines: ['#1DAE85', '#D635D8'], background: '#101820' } },
  { kind: 'colors', value: { popupBackground: '#FFFFFF', popupText: '#101820', popupAccent: '#4A9FE0', popupFrame: ['#1DAE85', '#D635D8'] } },
  { kind: 'colors', value: {} },
  { kind: 'notifyKeywords', value: ['trade'] },
  { kind: 'messageSound', value: 'typewriter-key' },
  { kind: 'messageVolume', value: 0.25 },
  { kind: 'notificationSound', value: 'none' },
  { kind: 'notificationVolume', value: 0.25 },
  { kind: 'fadeWhenIdle', value: true },
  { kind: 'autoHideMode', value: 'full' },
  { kind: 'idleCollapseSeconds', value: 30 },
  { kind: 'alwaysShowServerStats', value: false },
  { kind: 'stayOpen', value: true },
  { kind: 'layout', value: layoutEdit },
  { kind: 'layout', value: { order: [], hidden: [], defaultKey: null, colors: {} } },
]

export const inputs: { [K in Command]: Commands[K][0][] } = {
  account: [
    { kind: 'discover' }, { kind: 'pickFolder' }, { kind: 'retry' }, { kind: 'retrySave' },
    { kind: 'signIn' }, { kind: 'cancelSignIn' }, { kind: 'signOut' },
    { kind: 'chooseRoot', index: 0 },
    { kind: 'setName', name: 'PlayerA' },
  ],
  bridge_mode: [{ kind: 'check' }, { kind: 'turnOn' }, { kind: 'turnOff' }],
  panel: [
    { kind: 'openSettings' }, { kind: 'openAccount' }, { kind: 'close' },
    { kind: 'finish' },
  ],
  preferences: [
    ...changes.map(change => ({ kind: 'edit', change }) as const),
    { kind: 'resetDefaults' }, { kind: 'resetLayout' }, { kind: 'retrySave' },
    { kind: 'savePreset', slot: 1 }, { kind: 'saveLook', slot: 1 }, { kind: 'clearPreset', slot: 1 }, { kind: 'recallPreset', slot: 8 },
  ],
  binding: [
    { kind: 'begin', action: 'preset8' }, { kind: 'cancel' },
    { kind: 'commit', binding: { action: 'clickThrough', keybind: '', accepted: false } },
  ],
  navigate: [
    ...views.map(view => ({ kind: 'select', view }) as const),
    { kind: 'jump', key: '18446744073709551615' },
    { kind: 'ignore', sender: 'Player B' }, { kind: 'unignore', sender: 'Player B' },
    { kind: 'recent', emoji: '\u{1F44D}' },
  ],
  draft: [{ view: { kind: 'channel', id: 3 }, text: 'WTS' }],
  submit: [
    { view: { kind: 'channel', id: 1 }, text: 'Hello', route: { kind: 'message', channel: 1, peer: null } },
    { view: { kind: 'channel', id: 5 }, text: '/kick x', route: { kind: 'command', channel: 5, peer: null } },
    { view: { kind: 'combined' }, text: '/help', route: { kind: 'help' } },
    { view: { kind: 'combined' }, text: '/keybinds', route: { kind: 'keybinds' } },
    { view: { kind: 'combined' }, text: '/hide', route: { kind: 'hide' } },
    { view: { kind: 'combined' }, text: '/wiki', route: { kind: 'lookup', target: { kind: 'wiki', term: null } } },
    { view: { kind: 'combined' }, text: '/s hi', route: { kind: 'unavailable', reason: 'noBridge' } },
  ],
  surface: [
    { kind: 'hide' }, { kind: 'minimize' }, { kind: 'toggleMaximize' }, { kind: 'returnFocus' },
    { kind: 'expand' }, { kind: 'quit' }, { kind: 'collapse', height: 62.5 },
    { kind: 'settled', generation: '3' }, { kind: 'size', width: 520, height: 500 },
    { kind: 'startWithSystem', enabled: true }, { kind: 'clickThrough', enabled: true },
  ],
  layout: (['normal', 'editor', 'menu', 'picker', 'capture'] as const).map(context => ({
    generation: '2', width: 520.5, height: 500.5,
    regions: [{ x: 0.5, y: 0.5, width: 519.5, height: 62.25 }], context,
  })),
  gesture: [
    ...(['drag', 'n', 'ne', 'e', 'se', 's', 'sw', 'w', 'nw'] as const)
      .map(edge => ({ kind: 'begin', edge }) as const),
    { kind: 'move' }, { kind: 'end' }, { kind: 'cancel' },
  ],
  open_link: [
    { kind: 'documents' },
    { kind: 'chat', key: '7', span: 1 },
    { kind: 'app', target: { kind: 'wiki', term: 'Mothman' } },
    ...(['camp', 'nukecodes', 'serverstatus', 'updates', 'hudmodloader', 'textchat', 'register'] as const)
      .map(kind => ({ kind: 'app', target: { kind } }) as const),
  ],
  probe: (['shellCommit', 'inputReady', 'rangeCommit', 'composerFocus', 'sync'] as const)
    .map(mark => ({ mark, time: 12.5, first: '1', last: null, count: 100 })),
}

const codes: { [K in Code]: true } = {
  denied: true, invalid: true, stale: true, busy: true, closing: true, disconnected: true,
  unavailable: true, storage: true, cancelled: true, conflict: true, warning: true, native: true,
  offline: true, tooLong: true, wrongTarget: true, unwritten: true, uncertain: true, usage: true,
  noReplyPeer: true, noBridge: true, noGameRoute: true, gameNotRunning: true,
  notQueueable: true,
  unconfigured: true, slowSignIn: true, rateLimited: true, transport: true, certificate: true,
  protocol: true, readOnly: true, corrupt: true, incompatible: true,
  focusDenied: true, inputGrab: true, renewed: true, sentCommand: true, deliveryUnconfirmed: true,
  missedMessages: true, signInFailed: true,
}
const draft: Draft = {
  view: { kind: 'channel', id: 1 }, text: 'Hello',
  route: { kind: 'message', channel: 1, peer: null }, used: 5, limit: 300,
}

export const results: {
  draft: Draft[], submit: Submission[], gesture: GestureMode[], bridge_mode: BridgeMode[], fault: Fault[]
} = {
  draft: [draft, { view: { kind: 'inbox' }, text: '', route: { kind: 'unavailable', reason: 'usage' }, used: 0, limit: null }],
  submit: ['written', 'queued', 'help', 'keybinds', 'opened', 'hidden'],
  gesture: ['native', 'captured'],
  bridge_mode: ['needsMod', 'off', 'on'],
  fault: [
    ...(Object.keys(codes) as Code[]).map(code => ({ code, owner: null })),
    { code: 'conflict', owner: 'preset1' },
  ],
}

export const state: State = {
  build: {
    version: '1.0.0', channel: 'dev', platform: 'linux', portable: false, profiling: false, update: null,
  },
  account: {
    roots: ['Fallout 76 (Steam)'], selectedRoot: 'Fallout 76 (Steam)',
    selected: { source: 'service', id: '42' }, name: 'PlayerA', status: 'ready', expiryMs: '1900000000000', nameEntry: null,
    canSignIn: true, signInFailed: false, refreshUnsaved: false, onboarded: true,
  },
  session: { phase: 'connected', problem: null, moderator: false },
  window: {
    running: true, visible: true, focused: true, mode: 'expanded', pointer: 'normal', panel: 'none',
    generation: '1', collapseGeneration: '0', tray: true, startWithSystem: true, bounds,
  },
  preferences: {
    fadeWhenIdle: false, autoHideMode: 'tabs', idleCollapseSeconds: 25,
    appearance: {
      themeId: 'fo76-wasteland', fontId: 'theme', fontSize: 14, windowOpacity: 0.9, textOpacity: 0.95,
      scanlineIntensity: 0.08, showHints: true, showUnreadDots: true, showTimestamps: true,
      timestampFormat: '12h',
      mentionColor: null, colors: {},
    },
    notifications: {
      notifyKeywords: [], messageSound: 'none', messageVolume: 0.5, notificationSound: 'terminal-confirm', notificationVolume: 0.2,
    },
    layout: {
      order: [], hidden: [], defaultKey: null, colors: {}, ignoredSenders: [],
      alwaysShowServerStats: true, stayOpen: false, recentEmoji: [],
    },
    presets: Array.from({ length: 8 }, (_, i) => ({ keybind: `Shift+F${i + 1}`, bounds: i ? null : bounds, look: null })),
    keys: [
      { action: 'focus', keybind: 'Insert', status: 'active' },
      { action: 'toggle', keybind: 'Delete', status: 'active' },
      { action: 'settings', keybind: 'Home', status: 'suspended' },
      { action: 'nextChannel', keybind: 'PageDown', status: 'conflicting' },
      { action: 'prevChannel', keybind: 'PageUp', status: 'unavailable' },
      { action: 'clanChat', keybind: '', status: 'pending' },
      { action: 'goGlobal', keybind: '', status: 'pending' },
      { action: 'clickThrough', keybind: 'End', status: 'active' },
    ],
    dirty: false, problem: null,
  },
  chat: { view: { kind: 'channel', id: 1 }, dots: [3], mentions: ['2'], jump: '2', unread: ['3'], queued: 0, revealed: [7] },
  bridge: { status: 'live', names: ['Player A', 'Player B'], count: 2, sendable: [4, 7] },
}

export const rows: Row[] = [
  {
    key: '1', timestamp: '1800000000000', channel: 1, sender: 'Player B', tag: '[MOD]',
    tagColor: '#4A9FE0', color: '#C8A840', msgColor: null, peer: null, mention: false, keyword: false, playback: true,
    spans: [{ kind: 'text', value: 'See ' }, { kind: 'link', label: 'example.com/…', url: 'https://example.com/page' },
      { kind: 'break' }, { kind: 'text', value: 'second line' }],
  },
  {
    key: '2', timestamp: '1800000001000', channel: 6, sender: 'Player C', tag: null, tagColor: null,
    color: null, msgColor: '#FF6644', peer: null, mention: true, keyword: true, playback: false,
    spans: [
      { kind: 'text', value: '@Player_A', style: { bold: true, italic: false, underline: false, color: 'mention' } },
      { kind: 'text', value: ' join us', style: { bold: false, italic: true, underline: true, color: { rgb: '#50C878' } } },
    ],
  },
  {
    key: '3', timestamp: '1800000002000', channel: 8, sender: 'Player B', tag: null, tagColor: null,
    color: null, msgColor: null, peer: 'Player B', mention: false, keyword: false, playback: false,
    spans: [{ kind: 'text', value: 'Ready?' }],
  },
]

const sections = (Object.keys(state) as (keyof State)[])
  .map(kind => ({ kind: 'state', change: { kind, value: state[kind] } }) as Update)

export const updates: Update[] = ([
  { kind: 'snapshot', state, rows, drafts: [draft] },
  ...sections,
  { kind: 'feed', remove: ['1'], append: rows.slice(1) },
  { kind: 'draft', value: draft },
  ...(['focus', 'blur', 'wake', 'remeasure', 'activity'] as const)
    .map(kind => ({ kind: 'action', value: { kind } })),
  { kind: 'action', value: { kind: 'sound', cue: 'message' } },
  { kind: 'action', value: { kind: 'sound', cue: 'notification' } },
  { kind: 'action', value: { kind: 'center', key: '2' } },
  { kind: 'action', value: { kind: 'notice', code: 'sentCommand', verb: '/kick' } },
  { kind: 'action', value: { kind: 'notice', code: 'renewed', verb: null } },
] as Update[]).map(update => ({ ...update, accountGeneration: '5' }))
