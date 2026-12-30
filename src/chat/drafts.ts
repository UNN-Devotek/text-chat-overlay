import { createContext, useContext, useSyncExternalStore } from 'react'
import type { Store } from '../ipc/store'
import type { Command, Commands, Draft, Submission, View } from '../ipc/types'

type Entry = {
  view: View
  /** What the player sees. */
  text: string
  /** The last text that Rust and the player agreed on. */
  agreed: string
  route: Draft | null
  /** The text that a command replaced. It returns when the command is sent or cleared. */
  aside: string
  /** Changes when Rust replaces the visible text. */
  revision: number
  /** Settles when the last queued request has finished. */
  work: Promise<void> | null
}

export const keyOf = (view: View) => JSON.stringify(view.kind === 'whisper' ? [view.peer] : view.kind === 'channel' ? view.id : view.kind)

const peerOf = (draft: Draft | null) => draft && 'peer' in draft.route ? draft.route.peer : null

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
    entries.get(keyOf(view)) ?? { view, text: '', agreed: '', route: null, aside: '', revision: 0, work: null }

  function put(view: View, change: Partial<Entry>) {
    const next = { ...entryOf(view), ...change }
    entries.set(keyOf(view), next)
    listeners.forEach(notify => notify())
    return next
  }

  /** Calls Rust only while the present account is the current one, and drops an answer that comes later. */
  function accountCall() {
    const { generation: account } = store.get()!
    const check = () => {
      if (store.get()!.generation !== account) throw { code: 'stale', owner: null }
    }
    return async <K extends Command>(command: K, input: Commands[K][0]) => {
      check()
      const answer = await store.call(command, input)
      check()
      return answer
    }
  }
  type Call = ReturnType<typeof accountCall>

  async function resolve(call: Call, view: View, text: string): Promise<Draft> {
    const route = await call('draft', { view, text })
    put(view, { agreed: text, ...(entryOf(view).text === text && { route }) })
    return route
  }

  async function enqueue<T>(view: View, request: (call: Call) => Promise<T>): Promise<T> {
    const call = accountCall()
    const previous = entryOf(view).work
    const result = (async () => {
      await previous
      return request(call)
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
    const failed = await enqueue(view, call => resolve(call, view, text)).then(() => false, () => true)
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
      const { text, agreed, revision } = entryOf(draft.view)
      if (text === agreed || text === draft.text) {
        put(draft.view, { text: draft.text, agreed: draft.text, route: draft, revision: revision + Number(text !== draft.text) })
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
    /** Keeps the message in the composer while a command takes its place. */
    setAside(view: View) {
      const { text, aside } = entryOf(view)
      put(view, { aside: aside || (text.startsWith('/') ? '' : text) })
    },
    edit(view: View, text: string) {
      put(view, text ? { text } : { text: entryOf(view).aside, aside: '' })
      void pump(view)
    },
    /**
     * Rejects with a `Fault` and keeps the text. Text typed meanwhile stays in the composer.
     * A whisper goes only to the recipient that the composer shows now.
     */
    async submit(view: View): Promise<Submission | null> {
      const { text, route: shown } = entryOf(view)
      const recipient = peerOf(shown) ?? (view.kind === 'whisper' ? view.peer : null)
      const key = `${generation} ${keyOf(view)}`
      if (submitting.has(key) || !text.trim()) return null
      submitting.add(key)
      try {
        return await enqueue(view, async call => {
          const draft = await resolve(call, view, text)
          const peer = peerOf(draft)
          if (peer !== null && peer !== recipient) throw { code: 'wrongTarget', owner: null }
          const { revision } = entryOf(view)
          const result = await call('submit', { view, text, route: draft.route })
          const current = entryOf(view)
          if (current.revision === revision && current.text.startsWith(text)) {
            const rest = current.text.slice(text.length)
            put(view, { agreed: '', route: null, ...(rest ? { text: rest } : { text: current.aside, aside: '' }) })
          }
          return result
        })
      } finally {
        submitting.delete(key)
        void pump(view)
      }
    },
  }
}

type Drafts = ReturnType<typeof createDrafts>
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
