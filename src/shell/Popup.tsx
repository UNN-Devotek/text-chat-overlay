import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { useProjection } from '../ipc/store'
import { chatZoom } from './geometry'
import { useLayer, useShell, type Layer } from './surface'

export type Anchor = {
  x: number, y: number
  /** Which side of the point the popup touches. */
  alignX?: 'start' | 'end' | 'center', alignY?: 'below' | 'above' | 'center'
}
type Props = {
  at: Anchor, layer: Layer, role: string, label: string, className?: string, gap?: number
  /** Presses on the opener do not count as outside. */
  opener?: Element | null
  onClose: () => void, children: ReactNode
}

const start = (point: number, size: number, align?: string) =>
  align === 'end' || align === 'above' ? point - size : align === 'center' ? point - size / 2 : point
const clamp = (value: number, size: number, available: number, gap: number) =>
  Math.max(gap, Math.min(value, available - size - gap))

export function Popup({ at, layer, role, label, className = '', gap = 6, opener, onClose, children }: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const { surface } = useShell()
  useLayer(ref, layer)

  useLayoutEffect(() => {
    const element = ref.current!
    const zoom = chatZoom()
    element.style.zoom = String(zoom)
    element.style.maxWidth = `${(innerWidth - gap * 2) / zoom}px`
    element.style.maxHeight = `${(innerHeight - gap * 2) / zoom}px`
    const width = element.offsetWidth * zoom
    const height = element.offsetHeight * zoom
    element.style.left = `${clamp(start(at.x, width, at.alignX), width, innerWidth, gap) / zoom}px`
    element.style.top = `${clamp(start(at.y, height, at.alignY), height, innerHeight, gap) / zoom}px`
    surface.request()
  })

  const close = useRef(onClose)
  useEffect(() => { close.current = onClose })
  const covered = useProjection(({ state }) => state.window.panel !== 'none')
  // A popup of a panel opens while the panel already covers the chat.
  const [inPanel] = useState(covered)
  useEffect(() => { if (covered && !inPanel) close.current() }, [covered, inPanel])
  useEffect(() => {
    const element = ref.current!
    const press = (event: PointerEvent) => {
      const target = event.target as Node
      if (surface.isTop(element) && !element.contains(target) && !opener?.contains(target)) close.current()
    }
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key !== 'Escape' || !surface.isTop(element)) return
      event.preventDefault()
      event.stopImmediatePropagation()
      close.current()
      if (layer !== 'popup' && opener instanceof HTMLElement) opener.focus()
    }
    const resize = () => close.current()
    document.addEventListener('pointerdown', press, true)
    document.addEventListener('keydown', escape, true)
    addEventListener('resize', resize)
    return () => {
      document.removeEventListener('pointerdown', press, true)
      document.removeEventListener('keydown', escape, true)
      removeEventListener('resize', resize)
    }
  }, [surface, opener, layer])

  return createPortal(
    <div ref={ref} className={`popup ${className}`} role={role} aria-label={label} data-zoomed="">{children}</div>,
    document.body,
  )
}

/** Takes the focus without a scroll, so that a long dialog opens at its start. */
export function CloseButton({ onClick }: { onClick: () => void }) {
  const ref = useRef<HTMLButtonElement>(null)
  useEffect(() => ref.current!.focus({ preventScroll: true }), [])
  return <button ref={ref} type="button" className="button" onClick={onClick}>Close</button>
}

export type MenuItem = { label: string, run: () => void, mark?: ReactNode, keepOpen?: boolean }

function moveFocus(event: KeyboardEvent<HTMLDivElement>) {
  const items = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('button')]
  const index = items.indexOf(document.activeElement as HTMLButtonElement)
  const next = {
    ArrowDown: (index + 1) % items.length, ArrowUp: (index - 1 + items.length) % items.length,
    Home: 0, End: items.length - 1,
  }[event.key]
  if (next === undefined) return
  event.preventDefault()
  items[next]?.focus()
}

export function Menu({ items, onClose, ...popup }: Omit<Props, 'layer' | 'role' | 'children'> & { items: MenuItem[] }) {
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => ref.current?.querySelector('button')?.focus(), [])
  return (
    <Popup {...popup} layer="menu" role="menu" onClose={onClose}>
      <div ref={ref} onKeyDown={moveFocus}>
        {items.map(({ label, run, mark, keepOpen }) => (
          <button key={label} type="button" role="menuitem" className="menu-item" onClick={() => {
            if (!keepOpen) {
              onClose()
              if (popup.opener instanceof HTMLElement) popup.opener.focus({ preventScroll: true })
            }
            run()
          }}>{label}{mark}</button>
        ))}
      </div>
    </Popup>
  )
}
