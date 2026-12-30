import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { visualRect } from '../shell/geometry'
import { useShell } from '../shell/surface'
import { fromHsv, toHsv, type Hsv } from './hsv'

const HEX = /^#?([0-9a-f]{6})$/i
const STEP = 0.02
const share = (value: number) => Math.max(0, Math.min(1, value))

function Picker({ label, value, onChange }: { label: string, value: string, onChange: (value: string) => void }) {
  const { surface } = useShell()
  const popup = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLDivElement>(null)
  // Grey and black have no hue, so the picker keeps the last one itself.
  const [color, setColor] = useState(() => toHsv(value))
  const [text, setText] = useState(value)

  useLayoutEffect(() => {
    const element = popup.current!
    const body = element.closest('.tco-body')
    element.toggleAttribute('data-right', body !== null && visualRect(element).left < visualRect(body).left)
    return surface.open(element, 'picker')
  }, [surface])
  useEffect(() => {
    popup.current!.scrollIntoView?.({ block: 'nearest' })
    field.current!.focus({ preventScroll: true })
  }, [])

  function pick(change: Partial<Hsv>) {
    const next = { ...color, ...change }
    const hex = fromHsv(next)
    setColor(next)
    setText(hex)
    onChange(hex)
  }
  function type(entry: string) {
    setText(entry)
    const digits = HEX.exec(entry.trim())?.[1]
    if (!digits) return
    const hex = `#${digits.toUpperCase()}`
    setColor(toHsv(hex))
    onChange(hex)
  }
  function point(event: PointerEvent<HTMLDivElement>) {
    if (!(event.buttons & 1)) return
    event.currentTarget.setPointerCapture(event.pointerId)
    const { left, top, width, height } = visualRect(event.currentTarget)
    pick({ s: share((event.clientX - left) / width), v: share(1 - (event.clientY - top) / height) })
  }
  function move(event: KeyboardEvent) {
    const [s, v] = { ArrowLeft: [-STEP, 0], ArrowRight: [STEP, 0], ArrowUp: [0, STEP], ArrowDown: [0, -STEP] }[event.key] ?? []
    if (s === undefined) return
    event.preventDefault()
    pick({ s: share(color.s + s), v: share(color.v + v) })
  }

  const hue = Math.round(color.h)
  return (
    <div ref={popup} className="tco-picker" role="dialog" aria-label={label}>
      <div ref={field} className="tco-picker-field" role="slider" tabIndex={0} aria-label="Saturation and brightness"
        aria-valuenow={Math.round(color.s * 100)}
        aria-valuetext={`Saturation ${Math.round(color.s * 100)}%, brightness ${Math.round(color.v * 100)}%`}
        style={{ backgroundColor: `hsl(${hue} 100% 50%)` }} onPointerDown={point} onPointerMove={point} onKeyDown={move}>
        <i style={{ left: `${color.s * 100}%`, top: `${(1 - color.v) * 100}%` }} />
      </div>
      <input type="range" className="tco-picker-hue" aria-label="Hue" min={0} max={359} value={hue}
        onChange={event => pick({ h: Number(event.target.value) })} />
      <input type="text" className="tco-input" aria-label="Hex color" spellCheck={false} maxLength={7} value={text}
        onChange={event => type(event.target.value)} />
    </div>
  )
}

/** The picker of the system is a window of its own, which can hide behind the game. */
export function ColorInput({ label, resetLabel, value, fallback, onChange }: {
  label: string, resetLabel: string, value: string | null, fallback: string, onChange: (value: string | null) => void
}) {
  const [open, setOpen] = useState(false)
  const root = useRef<HTMLDivElement>(null)
  const button = useRef<HTMLButtonElement>(null)
  const color = (value ?? fallback).toUpperCase()

  useEffect(() => {
    if (!open) return
    const press = (event: globalThis.PointerEvent) => {
      if (!root.current!.contains(event.target as Node)) setOpen(false)
    }
    window.addEventListener('pointerdown', press)
    return () => window.removeEventListener('pointerdown', press)
  }, [open])

  return (
    <div ref={root} className="tco-color"
      onKeyDown={event => {
        if (!open || event.key !== 'Escape') return
        event.preventDefault()
        event.stopPropagation()
        setOpen(false)
        button.current!.focus()
      }}
      onBlur={event => {
        if (event.relatedTarget && !root.current!.contains(event.relatedTarget)) setOpen(false)
      }}>
      <button ref={button} type="button" className="tco-swatch" aria-label={`${label}: ${color}`} aria-haspopup="dialog"
        aria-expanded={open} style={{ backgroundColor: color }} onClick={() => setOpen(shown => !shown)} />
      {value && (
        <button type="button" className="tco-btn tco-btn-sm" aria-label={resetLabel} onClick={() => {
          setOpen(false)
          onChange(null)
        }}>
          Reset
        </button>
      )}
      {open && <Picker label={label} value={color} onChange={onChange} />}
    </div>
  )
}
