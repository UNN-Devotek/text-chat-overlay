import type { Backend } from '../src/ipc/backend'
import { rows as samples, state as sample } from '../src/ipc/fixtures'
import type { Command, Commands, Fault, Id, Route, Row, State, Update, View } from '../src/ipc/types'

type Body = Update extends infer U ? U extends Update ? Omit<U, 'accountGeneration'> : never : never

const reject = (code: Fault['code']): never => {
  throw { code, owner: null } satisfies Fault
}

function routeOf(view: View): Route {
  if (view.kind === 'whisper') return { kind: 'message', channel: 8, peer: view.peer }
  if (view.kind === 'inbox') return { kind: 'unavailable', reason: 'usage' }
  return { kind: 'message', channel: view.kind === 'channel' ? view.id : 1, peer: null }
}

/** Imitates the Rust process, so that the interface runs in a normal browser. */
export function fakeBackend(rowCount = 120): Backend {
  let state: State = structuredClone(sample)
  let key = 0
  let emit: (update: Body) => void = () => {}
  const nextRow = (row: Partial<Row>): Row => ({
    ...samples[key % samples.length], key: String(++key), timestamp: String(Date.now()), ...row,
  })
  const rows = Array.from({ length: rowCount }, () => nextRow({}))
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
        const dots = state.chat.dots.filter(id => input.view.kind !== 'channel' || id !== input.view.id)
        set('chat', { view: input.view, dots })
      }
      if (input.kind === 'jump') emit({ kind: 'action', value: { kind: 'center', key: input.key } })
      if (input.kind === 'dismiss') set('chat', { mentions: state.chat.mentions.filter(id => id !== input.key) })
      if (input.kind === 'ignore') {
        set('preferences', { layout: { ...layout, ignoredSenders: [...layout.ignoredSenders, input.sender] } })
      }
      if (input.kind === 'unignore') {
        const ignoredSenders = layout.ignoredSenders.filter(sender => sender !== input.sender)
        set('preferences', { layout: { ...layout, ignoredSenders } })
      }
    },
    draft: ({ view, text }) => ({
      view, text, route: routeOf(view), used: [...text].length,
      limit: view.kind === 'inbox' ? null : view.kind === 'whisper' ? 1000 : 300,
    }),
    submit({ text, route }) {
      if (route.kind === 'help' || route.kind === 'keybinds') return route.kind
      if (route.kind !== 'message') return reject('unavailable')
      if ([...text].length > 300) return reject('tooLong')
      const row = nextRow({
        channel: route.channel, peer: route.peer, sender: 'Player A', playback: false, mention: false,
        spans: [{ kind: 'text', value: text }],
      })
      setTimeout(() => emit({ kind: 'feed', remove: [], append: [row] }), 100)
      return 'written'
    },
    surface: input => input.kind === 'size' ? { ...state.window.bounds, width: input.width, height: input.height } : null,
    gesture: input => input.kind === 'begin' ? 'captured' : null,
    probe: () => performance.now(),
  }

  return {
    async call<K extends Command>(command: K, input: Commands[K][0]) {
      return (handlers[command]?.(input) ?? null) as Commands[K][1]
    },
    async subscribe(listener) {
      const accountGeneration: Id = '1'
      emit = update => listener({ ...update, accountGeneration } as Update)
      emit({ kind: 'snapshot', state, rows, drafts: [] })
    },
  }
}
