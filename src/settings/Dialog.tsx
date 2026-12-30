import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react'
import { useProjection } from '../ipc/store'
import { visualRect } from '../shell/geometry'
import { focusComposer } from '../shell/useComposerFocus'
import { scaleZoomValue } from '../styles/themes'
import { keyOf } from './shortcuts'

const FOCUSABLE = 'button:enabled, input:enabled, select:enabled, textarea:enabled, [tabindex]'

/** Scales the panel with the chat. The focused control stays in place, because it can be the slider of the scale. */
function useScale(panel: RefObject<HTMLDivElement | null>) {
  const zoom = useProjection(({ state }) => Number(scaleZoomValue(state.preferences.appearance.fontSize)) || 1)
  const applied = useRef(1)
  useLayoutEffect(() => {
    const element = panel.current!
    const control = element.contains(document.activeElement) ? document.activeElement! : element
    const { top } = visualRect(control, applied.current)
    element.style.setProperty('--tco-panel-zoom', String(zoom))
    applied.current = zoom
    const body = control.closest('.tco-body')
    if (body) body.scrollTop += (visualRect(control, zoom).top - top) / zoom
  }, [panel, zoom])
}

/**
 * Takes the focus when it opens and gives it back to the element that had it before, else to the composer.
 * The chat around it stays usable.
 */
export function Dialog({ title, detail, center, closeLabel, onClose, children }: {
  title: string
  detail?: string
  /** Stands in the middle of the head. */
  center?: ReactNode
  closeLabel: string
  onClose: () => void
  children: ReactNode
}) {
  const panel = useRef<HTMLDivElement>(null)
  useScale(panel)
  const [previous] = useState(() => document.activeElement)
  const titleId = useId()
  const close = useRef(onClose)
  useEffect(() => { close.current = onClose })

  useEffect(() => {
    panel.current!.focus()
    return () => {
      if (!previous?.isConnected) focusComposer()
      else if (previous instanceof HTMLElement) previous.focus({ preventScroll: true })
    }
  }, [previous])

  useEffect(() => {
    const keyDown = (event: KeyboardEvent) => {
      const isInChat = event.target instanceof Element && event.target.closest('#chat-root')
      if (event.defaultPrevented || isInChat) return
      if (event.key === 'Escape') {
        event.preventDefault()
        close.current()
      }
      if (keyOf(event) !== 'Tab') return
      const stops = [...panel.current!.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(({ tabIndex }) => tabIndex >= 0)
      const index = stops.indexOf(document.activeElement as HTMLElement)
      const inside = index >= 0 && index !== (event.shiftKey ? 0 : stops.length - 1)
      if (inside) return
      event.preventDefault()
      stops.at(event.shiftKey ? -1 : 0)?.focus({ focusVisible: true })
    }
    window.addEventListener('keydown', keyDown)
    return () => window.removeEventListener('keydown', keyDown)
  }, [])

  return (
    <div className="tco-layer">
      <div ref={panel} className="tco-panel" data-zoomed="" role="dialog" aria-labelledby={titleId} tabIndex={-1}>
        <div className="tco-head" data-drag="">
          <h2 id={titleId} className="tco-title">{title}</h2>
          {detail && <span className="tco-ver">{detail}</span>}
          {center}
          <button type="button" className="tco-head-close" aria-label={closeLabel} onClick={onClose}>×</button>
        </div>
        {children}
      </div>
    </div>
  )
}
