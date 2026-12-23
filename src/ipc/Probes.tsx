import { useLayoutEffect } from 'react'
import { useProjection, useStore, type Store } from './store'
import type { Probe, Row } from './types'

const pending = new WeakMap<Store, Probe[]>()

function record(store: Store, mark: Probe['mark'], rows: Row[] = [], start = 0, end = 0) {
  const build = store.get()?.state.build
  if (build?.channel !== 'dev' || !build.profiling) return
  const events = pending.get(store) ?? []
  events.push({
    mark, time: performance.now(),
    first: rows[start]?.key ?? null, last: rows[end - 1]?.key ?? null, count: end - start,
  })
  pending.set(store, events)
}

async function checkpoint(store: Store) {
  const events = pending.get(store)
  if (!events) return
  pending.set(store, [])
  const sync = { mark: 'sync', first: null, last: null, count: 0, time: performance.now() } as const
  await store.call('probe', sync)
  const midpoint = (sync.time + performance.now()) / 2
  for (const event of events) await store.call('probe', event)
  await store.call('probe', { ...sync, time: midpoint, count: 1 })
}

export function StartupProbes() {
  const store = useStore()
  const ready = useProjection(({ state }) => state.session.phase === 'connected'
    && state.account.status === 'ready' && state.window.panel === 'none')
  useLayoutEffect(() => {
    record(store, 'shellCommit')
    if (!pending.has(store)) return
    let queue = Promise.resolve()
    function capture(event?: KeyboardEvent) {
      if (event && (event.key !== 'F8' || event.repeat)) return
      queue = queue.then(() => checkpoint(store)).catch(() => console.warn('Performance sample unavailable'))
    }
    capture()
    window.addEventListener('keydown', capture)
    return () => window.removeEventListener('keydown', capture)
  }, [store])
  useLayoutEffect(() => {
    if (ready) record(store, 'inputReady')
  }, [store, ready])
  return null
}

export function RangeProbe({ rows, start, end }: { rows: Row[], start: number, end: number }) {
  const store = useStore()
  useLayoutEffect(() => {
    if (end > start) record(store, 'rangeCommit', rows, start, end)
  }, [store, rows, start, end])
  return null
}
