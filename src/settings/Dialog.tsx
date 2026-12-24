import { useEffect, useId, useRef, useState, type ReactNode } from 'react'
import { focusComposer } from '../shell/useComposerFocus'
import { keyOf } from './shortcuts'

const FOCUSABLE = 'button:enabled, input:enabled, select:enabled, textarea:enabled, [tabindex]'

/** Holds the focus while it is open and gives it back to the element that had it before, else to the composer. */
export function Dialog({ title, detail, closeLabel, onClose, closeOnBackdrop = true, showsChat = false, children }: {
  title: string
  detail?: string
  closeLabel: string
  onClose: () => void
  closeOnBackdrop?: boolean
  /** Leaves the upper part of the window to the chat. */
  showsChat?: boolean
  children: ReactNode
}) {
  const panel = useRef<HTMLDivElement>(null)
  // The chat turns inert in the same commit, so an effect would already find no focus.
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
      if (event.defaultPrevented) return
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
      stops.at(event.shiftKey ? -1 : 0)?.focus()
    }
    window.addEventListener('keydown', keyDown)
    return () => window.removeEventListener('keydown', keyDown)
  }, [])

  return (
    <div
      className={showsChat ? 'tco-backdrop below-chat' : 'tco-backdrop'}
      onMouseDown={e => {
        if (closeOnBackdrop && e.target === e.currentTarget) onClose()
      }}
    >
      <div ref={panel} className="tco-panel" role="dialog" aria-modal="true" aria-labelledby={titleId} tabIndex={-1}>
        <div className="tco-head" data-drag="">
          <h2 id={titleId} className="tco-title">{title}</h2>
          {detail && <span className="tco-ver">{detail}</span>}
          <button type="button" className="tco-head-close" aria-label={closeLabel} onClick={onClose}>×</button>
        </div>
        {children}
      </div>
    </div>
  )
}
