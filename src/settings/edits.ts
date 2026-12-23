import { useEffect, useRef, useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { Appearance, Change, Idle } from '../ipc/types'
import { applyAppearance } from '../styles/useAppearance'
import { formatFault } from './faults'

const DEBOUNCE_MS = 400

type SliderValues = Pick<Appearance, 'windowOpacity' | 'textOpacity' | 'scanlineIntensity' | 'fontSize'>
  & Pick<Idle, 'idleCollapseSeconds'>
export type SliderKind = keyof SliderValues

/** Sends appearance edits. A slider shows its value at once and returns to the accepted one after a rejection. */
export function useEdits(onError: (message: string | null) => void) {
  const store = useStore()
  const accepted = useProjection(({ state }) => state.preferences.appearance)
  const [drafts, setDrafts] = useState<Partial<SliderValues>>({})
  const pending = useRef(new Map<SliderKind, number>())
  const running = useRef(new Set<Promise<boolean>>())
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)

  useEffect(() => applyAppearance({ ...accepted, ...drafts }), [accepted, drafts])

  async function request(change: Change): Promise<boolean> {
    try {
      await store.call('preferences', { kind: 'edit', change })
      return true
    } catch (fault) {
      onError(formatFault(fault))
      applyAppearance(store.get()!.state.preferences.appearance)
      return false
    } finally {
      setDrafts(({ ...next }) => {
        if (next[change.kind as SliderKind] === change.value) delete next[change.kind as SliderKind]
        return next
      })
    }
  }

  function send(change: Change) {
    onError(null)
    const edit = request(change)
    running.current.add(edit)
    void edit.then(() => running.current.delete(edit))
  }

  /** Resolves to false when an edit was rejected. */
  async function flush(): Promise<boolean> {
    clearTimeout(timer.current)
    const values = [...pending.current]
    pending.current.clear()
    values.forEach(([kind, value]) => send({ kind, value }))
    return (await Promise.all(running.current)).every(Boolean)
  }

  const latestFlush = useRef(flush)
  useEffect(() => { latestFlush.current = flush })
  useEffect(() => () => void latestFlush.current(), [])

  function input(kind: SliderKind, value: number) {
    setDrafts(current => ({ ...current, [kind]: value }))
    pending.current.set(kind, value)
    clearTimeout(timer.current)
    timer.current = setTimeout(() => void flush(), DEBOUNCE_MS)
  }

  return { drafts, send, flush, input }
}
export type Edits = ReturnType<typeof useEdits>
