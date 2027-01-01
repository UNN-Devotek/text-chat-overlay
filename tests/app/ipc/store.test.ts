import { expect, onTestFinished, test, vi } from 'vitest'
import { tauriBackend, type Backend } from '../../../src/ipc/backend'
import { rows, state } from './fixtures'
import { inOrder } from '../../../src/ipc/inOrder'
import { createStore } from '../../../src/ipc/store'
import type { Update } from '../../../src/ipc/types'

function setup() {
  const streams: ((update: Update) => void)[] = []
  const call = vi.fn()
  const backend: Backend = { call, subscribe: async listener => void streams.push(listener) }
  const store = createStore(backend)
  void store.start()
  const send = (update: object, stream = 0) =>
    streams[stream]({ accountGeneration: '1', ...update } as Update)
  send({ kind: 'snapshot', state, rows, drafts: [] })
  return { store, streams, call, send }
}

test('sections, rows and drafts are replaced without touching the rest', () => {
  const { store, send } = setup()
  const before = store.get()!
  send({ kind: 'state', change: { kind: 'session', value: { phase: 'backoff', problem: 'transport' } } })
  send({ kind: 'feed', remove: ['1'], append: [{ ...rows[0], key: '9' }] })
  const draft = { view: { kind: 'whisper', peer: 'A' }, text: 'x' }
  send({ kind: 'draft', value: draft })
  send({ kind: 'draft', value: { ...draft, text: 'y' } })
  const after = store.get()!
  expect(after.state.session.phase).toBe('backoff')
  expect(after.state.chat).toBe(before.state.chat)
  expect(after.rows.map(row => row.key)).toEqual(['2', '3', '9'])
  expect(after.drafts.map(item => item.text)).toEqual(['y'])
})

test('updates of another account and of a replaced stream are ignored', async () => {
  const { store, streams, call, send } = setup()
  const action = vi.fn()
  store.onAction(action)
  send({ kind: 'feed', remove: ['1'], append: [], accountGeneration: '2' })
  send({ kind: 'action', value: { kind: 'focus' }, accountGeneration: '2' })
  expect(store.get()!.rows).toHaveLength(3)
  expect(action).not.toHaveBeenCalled()

  call.mockRejectedValueOnce({ code: 'stale', owner: null })
  await expect(store.call('navigate', { kind: 'jump', key: '2' })).rejects.toMatchObject({ code: 'stale' })
  expect(streams).toHaveLength(2)
  send({ kind: 'feed', remove: ['1'], append: [] })
  expect(store.get()!.rows).toHaveLength(3)
  send({ kind: 'action', value: { kind: 'focus' } }, 1)
  expect(action).toHaveBeenCalledOnce()
})

test('a rejected subscription is visible and can start again', async () => {
  const subscribe = vi.fn().mockRejectedValueOnce({ code: 'unavailable', owner: null }).mockResolvedValueOnce(undefined)
  const store = createStore({ call: vi.fn(), subscribe })
  await store.start()
  expect(store.failed()).toBe(true)
  await store.start()
  expect(store.failed()).toBe(false)
})

test('a lost snapshot is requested again, but not after it arrived', () => {
  vi.useFakeTimers()
  onTestFinished(() => void vi.useRealTimers())
  const streams: ((update: Update) => void)[] = []
  const store = createStore({ call: vi.fn(), subscribe: async listener => void streams.push(listener) })
  void store.start()
  vi.advanceTimersByTime(2999)
  expect(streams).toHaveLength(1)
  vi.advanceTimersByTime(1)
  expect(streams).toHaveLength(2)
  vi.advanceTimersByTime(5999)
  expect(streams).toHaveLength(2)
  streams[1]({ accountGeneration: '1', kind: 'snapshot', state, rows, drafts: [] })
  vi.advanceTimersByTime(60_000)
  expect(streams).toHaveLength(2)
  expect(store.get()).not.toBeNull()
})

test('packets arrive in order, and a lost one is reported in spite of later traffic', () => {
  vi.useFakeTimers()
  onTestFinished(() => void vi.useRealTimers())
  const got: string[] = []
  const lost = vi.fn()
  const receive = inOrder<string>(message => void got.push(message), lost)
  receive({ index: 1, message: 'b' })
  vi.advanceTimersByTime(2000)
  receive({ index: 0, message: 'a' })
  vi.advanceTimersByTime(60_000)
  expect(got).toEqual(['a', 'b'])
  expect(lost).not.toHaveBeenCalled()
  for (const index of [3, 4, 5]) {
    receive({ index, message: 'later' })
    vi.advanceTimersByTime(1000)
  }
  receive({ index: 2, message: 'late' })
  vi.advanceTimersByTime(60_000)
  expect(lost).toHaveBeenCalledOnce()
  expect(got).toHaveLength(2)
})

test('a first packet may take long, and a repeated one is no gap', () => {
  vi.useFakeTimers()
  onTestFinished(() => void vi.useRealTimers())
  const got: string[] = []
  const lost = vi.fn()
  const receive = inOrder<string>(message => void got.push(message), lost)
  receive({ index: 1, message: 'b' })
  vi.advanceTimersByTime(60_000)
  receive({ index: 0, message: 'a' })
  receive({ index: 0, message: 'a' })
  vi.advanceTimersByTime(60_000)
  expect(got).toEqual(['a', 'b'])
  expect(lost).not.toHaveBeenCalled()
})

test('the end of a stream in use counts as a loss', () => {
  const lost = vi.fn()
  const receive = inOrder<string>(vi.fn(), lost)
  receive({ index: 0, message: 'a' })
  receive({ index: 1 })
  expect(lost).toHaveBeenCalledOnce()
})

test('a new stream releases the handler of the one before', async () => {
  const handlers = new Map<number, unknown>()
  const invoke = vi.fn().mockResolvedValue(undefined)
  vi.stubGlobal('window', { __TAURI_INTERNALS__: {
    transformCallback: (handler: unknown) => {
      handlers.set(handlers.size + invoke.mock.calls.length, handler)
      return [...handlers.keys()].at(-1)
    },
    unregisterCallback: (id: number) => handlers.delete(id),
    invoke,
  } })
  onTestFinished(() => void vi.unstubAllGlobals())
  for (let count = 0; count < 3; count++) await tauriBackend.subscribe(vi.fn(), vi.fn())
  expect(handlers.size).toBe(1)
  expect(invoke.mock.lastCall?.[1]).toEqual({ stream: `__CHANNEL__:${[...handlers.keys()][0]}` })
})

test('a lost update starts one new stream', () => {
  const lost: (() => void)[] = []
  const store = createStore({ call: vi.fn(), subscribe: async (_, onLost) => void lost.push(onLost) })
  void store.start()
  lost[0]()
  lost[0]()
  expect(lost).toHaveLength(2)
})
