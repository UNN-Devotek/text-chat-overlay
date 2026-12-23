import { useLayoutEffect } from 'react'
import { useProjection, useStore, type Store } from './store'
import type { Probe, Row } from './types'

function record(store: Store, mark: Probe['mark'], rows: Row[] = []) {
  const build = store.get()?.state.build
  if (build?.channel !== 'dev' || !build.profiling) return
  void store.call('probe', {
    mark, time: performance.timeOrigin + performance.now(),
    first: rows[0]?.key ?? null, last: rows.at(-1)?.key ?? null, count: rows.length,
  }).catch(() => console.warn('Performance sample unavailable'))
}

export function StartupProbes() {
  const store = useStore()
  const ready = useProjection(({ state }) => state.session.phase === 'connected'
    && state.account.status === 'ready' && state.window.panel === 'none')
  useLayoutEffect(() => record(store, 'shellCommit'), [store])
  useLayoutEffect(() => {
    if (ready) record(store, 'inputReady')
  }, [store, ready])
  return null
}

export function RangeProbe({ rows, start, end }: { rows: Row[], start: number, end: number }) {
  const store = useStore()
  useLayoutEffect(() => {
    if (end > start) record(store, 'rangeCommit', rows.slice(start, end))
  }, [store, rows, start, end])
  return null
}
