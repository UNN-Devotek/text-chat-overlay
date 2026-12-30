import { useCallback, useEffect, useRef, useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { Appearance, Change, Idle, Notifications, State } from '../ipc/types'
import { applyAppearance } from '../styles/useAppearance'
import { formatFault, type OnError } from './faults'

const DEBOUNCE_MS = 400

type SliderValues = Pick<Appearance, 'windowOpacity' | 'textOpacity' | 'scanlineIntensity' | 'fontSize'>
  & Pick<Idle, 'idleCollapseSeconds'> & Pick<Notifications, 'messageVolume' | 'notificationVolume'>
type SliderKind = keyof SliderValues

const acceptedValues = ({ appearance, notifications, idleCollapseSeconds }: State['preferences']): SliderValues =>
  ({ ...appearance, ...notifications, idleCollapseSeconds })

/** Sends settings edits. A slider shows its value at once and returns to the accepted one after a rejection. */
export function useEdits(onError: OnError) {
  const store = useStore()
  const preferences = useProjection(({ state }) => state.preferences)
  const { appearance } = preferences
  const [drafts, setDrafts] = useState<Partial<SliderValues>>({})
  const pending = useRef(new Map<SliderKind, number>())
  const running = useRef(new Set<Promise<boolean>>())
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)

  useEffect(() => applyAppearance({ ...appearance, ...drafts }), [appearance, drafts])

  /** An answer can arrive before the state that holds its value. */
  const dropAccepted = useCallback(() => {
    const accepted = acceptedValues(store.get()!.state.preferences)
    setDrafts(current => {
      const applied = (Object.keys(current) as SliderKind[]).filter(kind =>
        current[kind] === accepted[kind] && !pending.current.has(kind))
      if (!applied.length) return current
      const next = { ...current }
      for (const kind of applied) delete next[kind]
      return next
    })
  }, [store])
  useEffect(dropAccepted, [dropAccepted, preferences])

  async function request(change: Change): Promise<boolean> {
    try {
      await store.call('preferences', { kind: 'edit', change })
      dropAccepted()
      return true
    } catch (fault) {
      onError(formatFault(fault))
      applyAppearance(store.get()!.state.preferences.appearance)
      setDrafts(({ ...next }) => {
        if (next[change.kind as SliderKind] === change.value) delete next[change.kind as SliderKind]
        return next
      })
      return false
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

  async function resetDefaults() {
    clearTimeout(timer.current)
    pending.current.clear()
    setDrafts({})
    await Promise.all(running.current)
    await store.call('preferences', { kind: 'resetDefaults' })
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

  const slider = (kind: SliderKind) => ({
    value: drafts[kind] ?? acceptedValues(preferences)[kind],
    onInput: (value: number) => input(kind, value),
    onCommit: () => void flush(),
  })

  return { send, flush, resetDefaults, slider }
}
export type Edits = ReturnType<typeof useEdits>
