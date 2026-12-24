import type { Backend } from '../../../src/ipc/backend'
import { state as sample } from '../ipc/fixtures'
import type { BridgeMod, Command, Commands, Fault, Id, Row, State, UiAction, Update } from '../../../src/ipc/types'
import { draftOf } from './routes'
import { samples } from './rows'

const EXPAND_MS = 240

type Body = Update extends infer U ? U extends Update ? Omit<U, 'accountGeneration'> : never : never

const reject = (code: Fault['code']): never => {
  throw { code, owner: null } satisfies Fault
}

/** Imitates the Rust process, so that the interface runs in a normal browser. */
export function createFake(rowCount = 120) {
  let state: State = structuredClone(sample)
  let bridgeMod: BridgeMod = 'absent'
  let key = 0
  let generation: Id = '1'
  let emit: (update: Body) => void = () => {}
  const nextRow = (row: Partial<Row>): Row => ({
    ...samples[key % samples.length], key: String(++key), timestamp: String(Date.now()), ...row,
  })
  let rows = Array.from({ length: rowCount }, () => nextRow({}))
  function feed(append: Row[], remove: Id[] = []) {
    rows = [...rows.filter(row => !remove.includes(row.key)), ...append]
    emit({ kind: 'feed', remove, append })
  }
  const act = (value: UiAction) => emit({ kind: 'action', value })
  function snapshot(accountGeneration = generation) {
    generation = accountGeneration
    emit({ kind: 'snapshot', state, rows, drafts: [] })
  }
  function set<K extends keyof State>(kind: K, value: Partial<State[K]>) {
    state = { ...state, [kind]: { ...state[kind], ...value } }
    emit({ kind: 'state', change: { kind, value: state[kind] } } as Body)
  }

  const handlers: { [K in Command]?: (input: Commands[K][0]) => Commands[K][1] | void } = {
    panel(input) {
      const panel = { openSettings: 'settings', openAccount: 'account', close: 'none', finish: 'none' } as const
      set('window', { panel: panel[input.kind] })
      if (input.kind === 'finish') set('account', { onboarded: true })
    },
    account(input) {
      if (input.kind === 'signOut') set('account', { status: 'signedOut', selected: null })
      if (input.kind === 'signIn') set('account', { status: 'signingIn' })
      if (input.kind === 'cancelSignIn') set('account', { status: 'signedOut' })
      if (input.kind === 'chooseAccount') set('account', { status: 'ready', selected: input.account })
    },
    bridge_mod(input) {
      if (input.kind === 'install') bridgeMod = 'installed'
      if (input.kind === 'remove') bridgeMod = 'absent'
      return bridgeMod
    },
    preferences(input) {
      if (input.kind === 'resetDefaults') set('preferences', structuredClone(sample.preferences))
      if (input.kind !== 'edit') return
      const { kind, value } = input.change
      const { appearance, notifications, layout } = state.preferences
      if (kind in appearance) set('preferences', { appearance: { ...appearance, [kind]: value } })
      else if (kind in notifications) set('preferences', { notifications: { ...notifications, [kind]: value } })
      else if (kind === 'layout') set('preferences', { layout: { ...layout!, ...value } })
      else if (kind === 'alwaysShowServerStats') set('preferences', { layout: { ...layout!, [kind]: value } })
      else set('preferences', { [kind]: value })
    },
    binding(input) {
      if (input.kind !== 'commit') return
      const { action, keybind } = input.binding
      const owner = state.preferences.keys.find(key => keybind && key.keybind === keybind && key.action !== action)
      if (owner) throw { code: 'conflict', owner: owner.action } satisfies Fault
      set('preferences', {
        keys: state.preferences.keys.map(key => key.action === action ? { ...key, keybind } : key),
      })
    },
    navigate(input) {
      const layout = state.preferences.layout!
      if (input.kind === 'select') {
        const { view } = input
        const dots = state.chat.dots.filter(id => view.kind !== 'channel' || id !== view.id)
        const seen = new Set(rows.filter(row => view.kind === 'whisper' && row.peer === view.peer).map(row => row.key))
        set('chat', { view, dots, unread: state.chat.unread.filter(id => !seen.has(id)) })
      }
      if (input.kind === 'jump') {
        const row = rows.find(({ key }) => key === input.key)
        const mentions = state.chat.mentions.filter(id => id !== input.key)
        set('chat', { mentions, ...(row && { view: { kind: 'channel', id: row.channel } as State['chat']['view'] }) })
        act({ kind: 'center', key: input.key })
      }
      if (input.kind === 'recent') {
        const recentEmoji = [...new Set([input.emoji, ...layout.recentEmoji])].slice(0, 16)
        set('preferences', { layout: { ...layout, recentEmoji } })
      }
      if (input.kind === 'ignore') {
        set('preferences', { layout: { ...layout, ignoredSenders: [...layout.ignoredSenders, input.sender] } })
      }
      if (input.kind === 'unignore') {
        const ignoredSenders = layout.ignoredSenders.filter(sender => sender !== input.sender)
        set('preferences', { layout: { ...layout, ignoredSenders } })
      }
    },
    draft: ({ view, text }) => draftOf(view, text),
    submit({ view, text }) {
      const { route, body, used, limit } = draftOf(view, text)
      if (route.kind === 'help' || route.kind === 'keybinds') return route.kind
      if (route.kind === 'lookup') return 'opened'
      if (route.kind === 'unavailable') return reject(route.reason)
      if (route.kind !== 'message' && route.kind !== 'command') return 'hidden'
      if (limit !== null && used > limit) return reject('tooLong')
      const { channel, peer } = route
      if (state.session.phase !== 'connected') {
        if (route.kind === 'command' || ![1, 3, 6].includes(channel)) return reject('offline')
        set('chat', { queued: state.chat.queued + 1 })
        act({ kind: 'blur' })
        return 'queued'
      }
      if (route.kind === 'command') act({ kind: 'notice', code: 'sentCommand', verb: text.trim().split(/\s/)[0] })
      else {
        const row = nextRow({
          ...samples[0], tag: null, channel, peer, sender: 'Player A', playback: false,
          spans: [{ kind: 'text', value: body }],
        })
        setTimeout(() => feed([row]), 100)
      }
      emit({ kind: 'draft', value: { ...draftOf(view, ''), text: '' } })
      if (channel !== 8) act({ kind: 'blur' })
      return 'written'
    },
    surface(input) {
      const { mode, collapseGeneration, bounds } = state.window
      if (input.kind === 'collapse') {
        const next = String(Number(collapseGeneration) + 1)
        if (mode === 'expanded') set('window', { mode: 'collapsing', collapseGeneration: next })
      }
      if (input.kind === 'settled' && mode === 'collapsing' && input.generation === collapseGeneration) {
        set('window', { mode: 'collapsed' })
      }
      if (input.kind === 'expand') {
        set('window', { mode: 'expanding' })
        setTimeout(() => { if (state.window.mode === 'expanding') set('window', { mode: 'expanded' }) }, EXPAND_MS)
      }
      if (input.kind === 'returnFocus') act({ kind: 'blur' })
      return input.kind === 'size' ? { ...bounds, width: input.width, height: input.height } : null
    },
    gesture: input => input.kind === 'begin' ? 'captured' : null,
    probe: () => performance.now(),
  }

  const backend: Backend = {
    async call<K extends Command>(command: K, input: Commands[K][0]) {
      return (handlers[command]?.(input) ?? null) as Commands[K][1]
    },
    async subscribe(listener) {
      emit = update => listener({ ...update, accountGeneration: generation } as Update)
      snapshot()
    },
  }
  return {
    backend, set, feed, act, snapshot,
    rows: () => rows,
    /** Adds live rows. Fields in `row` replace those of the samples. */
    arrive: (count: number, row: Partial<Row> = {}) =>
      feed(Array.from({ length: count }, () => nextRow({ playback: false, ...row }))),
  }
}

export type Fake = ReturnType<typeof createFake>
