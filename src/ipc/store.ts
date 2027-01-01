import { createContext, useContext, useSyncExternalStore } from 'react'
import type { Backend } from './backend'
import type { Command, Commands, Draft, Fault, Id, Row, State, UiAction, Update, View } from './types'

/** How long the first snapshot may take. Each further attempt waits twice as long. */
const SNAPSHOT_MS = 3000

export type Projection = { generation: Id, state: State, rows: Row[], drafts: Draft[] }

export const sameView = (a: View, b: View) =>
  a.kind === b.kind
  && (a.kind !== 'channel' || a.id === (b as typeof a).id)
  && (a.kind !== 'whisper' || a.peer === (b as typeof a).peer)

function reduce(current: Projection | null, update: Update): Projection | null {
  const { accountGeneration: generation } = update
  if (update.kind === 'snapshot') {
    return { generation, state: update.state, rows: update.rows, drafts: update.drafts }
  }
  if (!current || current.generation !== generation) return current
  switch (update.kind) {
    case 'state':
      return { ...current, state: { ...current.state, [update.change.kind]: update.change.value } }
    case 'feed': {
      const removed = new Set(update.remove)
      const kept = removed.size ? current.rows.filter(row => !removed.has(row.key)) : current.rows
      return { ...current, rows: [...kept, ...update.append] }
    }
    case 'draft':
      return {
        ...current,
        drafts: [...current.drafts.filter(draft => !sameView(draft.view, update.value.view)), update.value],
      }
    case 'action':
      return current
  }
}

export function createStore(backend: Backend) {
  let projection: Projection | null = null
  let stream = 0
  let failed = false
  let retry: ReturnType<typeof setTimeout>
  const listeners = new Set<(update?: Update) => void>()
  const actions = new Set<(action: UiAction) => void>()

  const notifyAll = (update?: Update) => listeners.forEach(notify => notify(update))

  async function start(limit = SNAPSHOT_MS) {
    const current = ++stream
    failed = false
    clearTimeout(retry)
    retry = setTimeout(() => void start(limit * 2), limit)
    notifyAll()
    try {
      await backend.subscribe(update => receive(current, update), () => { if (current === stream) void start() })
    } catch {
      if (current !== stream) return
      clearTimeout(retry)
      failed = true
      notifyAll()
    }
  }

  function receive(current: number, update: Update) {
    if (current !== stream) return
    if (update.kind === 'snapshot') clearTimeout(retry)
    const next = reduce(projection, update)
    if (next !== projection) {
      projection = next
      notifyAll(update)
    }
    if (update.kind === 'action' && update.accountGeneration === projection?.generation) {
      actions.forEach(notify => notify(update.value))
    }
  }

  return {
    /** Never rejects. `failed` tells whether the page has no stream. */
    start: () => start(),
    failed: () => failed,
    get: () => projection,
    watch(notify: (update?: Update) => void) {
      listeners.add(notify)
      return () => void listeners.delete(notify)
    },
    onAction(notify: (action: UiAction) => void) {
      actions.add(notify)
      return () => void actions.delete(notify)
    },
    /** Rejects with a `Fault`. */
    async call<K extends Command>(command: K, input: Commands[K][0]): Promise<Commands[K][1]> {
      try {
        return await backend.call(command, input, projection?.generation ?? '0')
      } catch (fault) {
        if ((fault as Fault).code === 'stale') void start()
        throw fault
      }
    },
  }
}

export type Store = ReturnType<typeof createStore>
export const StoreContext = createContext<Store | null>(null)

export function useStore(): Store {
  const store = useContext(StoreContext)
  if (!store) throw new Error('Missing store')
  return store
}

/** `select` must return a value of the projection itself, so that unrelated updates do not render. */
export function useProjection<T>(select: (projection: Projection) => T): T {
  const store = useStore()
  return useSyncExternalStore(store.watch, () => {
    const projection = store.get()
    if (!projection) throw new Error('Missing snapshot')
    return select(projection)
  })
}
