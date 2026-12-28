import { useEffect } from 'react'
import { sameView, useProjection, useStore } from '../ipc/store'
import { isEditable } from './geometry'
import { gestureActive } from './gesture'
import type { Surface } from './surface'

const TICK_MS = 1000

export function useIdle(surface: Surface, collapse: () => void) {
  const store = useStore()
  const fadeWhenIdle = useProjection(({ state }) => state.preferences.fadeWhenIdle)
  const idleCollapseSeconds = useProjection(({ state }) => state.preferences.idleCollapseSeconds)

  useEffect(() => {
    let last = Date.now()
    let expanding = ''
    let pointer = ''
    let { view } = store.get()!.state.chat
    let { visible } = store.get()!.state.window

    function wake() {
      last = Date.now()
      const { mode, collapseGeneration } = store.get()!.state.window
      if ((mode !== 'collapsed' && mode !== 'collapsing') || expanding === collapseGeneration) return
      expanding = collapseGeneration
      store.call('surface', { kind: 'expand' }).catch(() => { expanding = '' })
    }
    // Browsers repeat the last mouse position when content moves under a resting pointer.
    const move = (event: MouseEvent) => {
      const position = `${event.screenX},${event.screenY}`
      if (position !== pointer) wake()
      pointer = position
    }
    function tick() {
      const { panel, mode } = store.get()!.state.window
      if (!fadeWhenIdle) return wake()
      const typing = document.hasFocus() && isEditable(document.activeElement)
      if (panel !== 'none' || surface.hasLayers() || gestureActive() || typing) {
        last = Date.now()
      }
      if (mode === 'expanded' && Date.now() - last >= idleCollapseSeconds * 1000) collapse()
    }

    const unwatch = store.watch(() => {
      const { chat, window } = store.get()!.state
      if (!sameView(chat.view, view) || (window.visible && !visible)) wake()
      view = chat.view
      visible = window.visible
    })
    const unaction = store.onAction(({ kind }) => {
      if (kind === 'activity' || kind === 'wake' || kind === 'focus') wake()
    })
    const events = ['mousedown', 'keydown', 'wheel'] as const
    events.forEach(name => document.addEventListener(name, wake, { capture: true, passive: true }))
    document.addEventListener('mousemove', move, true)
    const timer = fadeWhenIdle ? setInterval(tick, TICK_MS) : undefined
    if (!fadeWhenIdle) tick()
    return () => {
      unwatch()
      unaction()
      events.forEach(name => document.removeEventListener(name, wake, true))
      document.removeEventListener('mousemove', move, true)
      clearInterval(timer)
    }
  }, [store, surface, collapse, fadeWhenIdle, idleCollapseSeconds])
}
