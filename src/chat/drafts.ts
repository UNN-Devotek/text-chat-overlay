import { createContext, useContext, useSyncExternalStore } from 'react'
import type { Store } from '../ipc/store'
import type { Draft, Submission, View } from '../ipc/types'

type Entry = {
  view: View
  /** What the player sees. */
  text: string
  /** The last text that Rust and the player agreed on. */
  agreed: string
  route: Draft | null
  /** Settles when the last queued request has finished. */
  work: Promise<void> | null
}

const keyOf = (view: View) => JSON.stringify(view.kind === 'whisper' ? [view.peer] : view.kind === 'channel' ? view.id : view.kind)

/**
 * Keeps the text of every view. Edits reach Rust one at a time and only the newest is sent.
 * A change from Rust never replaces text that Rust has not seen.
 */
export function createDrafts(store: Store) {
  const entries = new Map<string, Entry>()
  const listeners = new Set<() => void>()
  let seen: Draft[] = []
  let generation = ''
  const submitting = new Set<string>()

  const entryOf = (view: View): Entry =>
    entries.get(keyOf(view)) ?? { view, text: '', agreed: '', route: null, work: null }

  function put(view: View, change: Partial<Entry>) {
    const next = { ...entryOf(view), ...change }
    entries.set(keyOf(view), next)
    listeners.forEach(notify => notify())
    return next
  }

  async function resolve(view: View, text: string): Promise<Draft> {
    const { generation: account } = store.get()!
    const route = await store.call('draft', { view, text })
    if (store.get()!.generation !== account) throw { code: 'stale', owner: null }
    put(view, { agreed: text, ...(entryOf(view).text === text && { route }) })
    return route
  }

  async function enqueue<T>(view: View, request: () => Promise<T>): Promise<T> {
    const previous = entryOf(view).work
    const result = (async () => {
      await previous
      return request()
    })()
    const work = result.then(() => {}, () => {})
    put(view, { work })
    await work
    if (entryOf(view).work === work) put(view, { work: null })
    return result
  }

  async function pump(view: View) {
    const { text, agreed, work } = entryOf(view)
    if (work || text === agreed) return
    const failed = await enqueue(view, () => resolve(view, text)).then(() => false, () => true)
    if (!failed || entryOf(view).text !== text) await pump(view)
  }

  function receive() {
    const projection = store.get()
    if (!projection || projection.drafts === seen) return
    if (projection.generation !== generation) {
      entries.clear()
      generation = projection.generation
      seen = []
    }
    const changed = projection.drafts.filter(draft => !seen.includes(draft))
    seen = projection.drafts
    for (const draft of changed) {
      const { text, agreed } = entryOf(draft.view)
      if (text === agreed || text === draft.text) {
        put(draft.view, { text: draft.text, agreed: draft.text, route: draft })
      }
    }
  }
  receive()

  return {
    observe: () => store.watch(receive),
    get: (view: View): Entry | undefined => entries.get(keyOf(view)),
    watch(notify: () => void) {
      listeners.add(notify)
      return () => void listeners.delete(notify)
    },
    edit(view: View, text: string) {
      put(view, { text })
      void pump(view)
    },
    /** Rejects with a `Fault` and keeps the text. Text typed meanwhile stays in the composer. */
    async submit(view: View): Promise<{ result: Submission, draft: Draft } | null> {
      const { text } = entryOf(view)
      const key = keyOf(view)
      if (submitting.has(key) || !text.trim()) return null
      submitting.add(key)
      try {
        return await enqueue(view, async () => {
          const draft = await resolve(view, text)
          const result = await store.call('submit', { view, text, route: draft.route })
          const { text: current } = entryOf(view)
          if (current.startsWith(text)) put(view, { text: current.slice(text.length), agreed: '', route: null })
          return { result, draft }
        })
      } finally {
        submitting.delete(key)
        void pump(view)
      }
    },
  }
}

export type Drafts = ReturnType<typeof createDrafts>
export const DraftsContext = createContext<Drafts | null>(null)

export function useDrafts(): Drafts {
  const drafts = useContext(DraftsContext)
  if (!drafts) throw new Error('Missing drafts')
  return drafts
}

export function useDraft(view: View): Entry | undefined {
  const drafts = useDrafts()
  return useSyncExternalStore(drafts.watch, () => drafts.get(view))
}
