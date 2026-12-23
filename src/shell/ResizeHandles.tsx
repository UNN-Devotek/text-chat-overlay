import { useProjection, useStore } from '../ipc/store'
import { startGesture } from './gesture'

const EDGES = ['n', 'e', 's', 'w', 'ne', 'se', 'sw', 'nw'] as const

export function ResizeHandles() {
  const store = useStore()
  const platform = useProjection(({ state }) => state.build.platform)
  const mode = useProjection(({ state }) => state.window.mode)
  const panel = useProjection(({ state }) => state.window.panel)
  if (platform !== 'linux' || mode !== 'expanded' || panel !== 'none') return null
  return EDGES.map(edge => (
    <div key={edge} className={`resize resize-${edge}`} onPointerDown={event => {
      if (event.button !== 0) return
      event.preventDefault()
      void startGesture(store, event.nativeEvent, edge)
    }} />
  ))
}
