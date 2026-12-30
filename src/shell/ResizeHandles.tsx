import { useProjection, useStore } from '../ipc/store'
import { startGesture } from './gesture'

const EDGES = ['n', 'e', 's', 'w', 'ne', 'se', 'sw', 'nw'] as const

export function ResizeHandles() {
  const store = useStore()
  const mode = useProjection(({ state }) => state.window.mode)
  if (mode !== 'expanded') return null
  return EDGES.map(edge => (
    <div key={edge} className={`resize resize-${edge}`} onPointerDown={event => {
      if (event.button !== 0) return
      event.preventDefault()
      void startGesture(store, event.nativeEvent, edge)
    }} />
  ))
}
