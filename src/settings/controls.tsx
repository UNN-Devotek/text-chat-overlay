import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import type { Binding, BindingTarget, Key } from '../ipc/types'
import { useStore } from '../ipc/store'
import { useShell } from '../shell/surface'
import { formatFault, isFault } from './faults'
import { accelFromEvent, gameReservedWarning, prettyAccel } from './shortcuts'

/** Scrolls the control into view when a message appears below it. */
function useReveal(message: unknown) {
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (message) void ref.current!.scrollIntoView?.({ block: 'nearest' })
  }, [message])
  return ref
}

export function Toggle({
  label,
  checked,
  disabled,
  onChange,
}: {
  label: string
  checked: boolean
  disabled?: boolean
  onChange: (value: boolean) => void
}) {
  const id = useId()
  return (
    <div className="tco-row">
      <label className="tco-toggle" htmlFor={id}>
        <input
          id={id}
          type="checkbox"
          className="tco-checkbox"
          checked={checked}
          disabled={disabled}
          onChange={e => onChange(e.target.checked)}
        />
        <span>{label}</span>
      </label>
    </div>
  )
}

export function Slider({
  label,
  min,
  max,
  step,
  value,
  format,
  onInput,
  onCommit,
}: {
  label: string
  min: number
  max: number
  step: number
  value: number
  format: (v: number) => string
  onInput: (v: number) => void
  onCommit: () => void
}) {
  const id = useId()
  return (
    <div className="tco-row">
      <label className="tco-lbl" htmlFor={id}>{label}</label>
      <div className="tco-line">
        <input
          id={id}
          type="range"
          className="tco-range"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={e => onInput(Number(e.target.value))}
          onPointerUp={onCommit}
          onKeyUp={onCommit}
        />
        <span className="tco-val" aria-live="polite">{format(value)}</span>
      </div>
    </div>
  )
}

export function SelectPopover<T extends string>({
  label,
  ariaLabel,
  value,
  options,
  onChange,
  onPreview,
}: {
  label: string
  ariaLabel: string
  value: T
  options: readonly { id: T, label: string }[]
  onChange: (id: T) => void
  /** Adds a play button to every option except `none`. The right arrow key plays too. */
  onPreview?: (id: T) => void
}) {
  const { surface } = useShell()
  const [open, setOpen] = useState(false)
  const rootRef = useRef<HTMLDivElement>(null)
  const buttonRef = useRef<HTMLButtonElement>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const optionRefs = useRef<(HTMLButtonElement | null)[]>([])
  const listId = useId()
  const labelId = useId()

  const selectedLabel = options.find(opt => opt.id === value)?.label ?? value

  useLayoutEffect(() => open ? surface.open(listRef.current!, 'picker') : undefined, [surface, open])

  useEffect(() => {
    if (!open) return
    listRef.current!.scrollIntoView?.({ block: 'nearest' })
    const index = Math.max(0, options.findIndex(opt => opt.id === value))
    optionRefs.current[index]?.focus()
  }, [open, options, value])

  useEffect(() => {
    if (!open) return
    const onPointerDown = (e: PointerEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false)
      }
    }
    window.addEventListener('pointerdown', onPointerDown)
    return () => window.removeEventListener('pointerdown', onPointerDown)
  }, [open])

  function close(focusButton: boolean) {
    setOpen(false)
    if (focusButton) buttonRef.current?.focus()
  }

  return (
    <div className="tco-row" ref={rootRef}>
      <span className="tco-lbl" id={labelId}>{label}</span>
      <div
        className="tco-select"
        onKeyDown={e => {
          if (!open) return
          if (e.key === 'Escape') {
            e.preventDefault()
            e.stopPropagation()
            close(true)
          } else if (e.key === 'Tab') {
            close(false)
          } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp' || e.key === 'Home' || e.key === 'End') {
            e.preventDefault()
            const current = optionRefs.current.findIndex(el => el === document.activeElement)
            const next = e.key === 'Home'
              ? 0
              : e.key === 'End'
                ? options.length - 1
                : (current + (e.key === 'ArrowDown' ? 1 : -1) + options.length) % options.length
            optionRefs.current[next]?.focus()
          } else if (e.key === 'ArrowRight' && onPreview) {
            e.preventDefault()
            const option = options[optionRefs.current.findIndex(el => el === document.activeElement)]
            if (option) onPreview(option.id)
          }
        }}
        onBlur={e => {
          if (!rootRef.current?.contains(e.relatedTarget as Node | null)) setOpen(false)
        }}
      >
        <button
          ref={buttonRef}
          type="button"
          className="tco-select-btn"
          aria-label={ariaLabel}
          aria-labelledby={labelId}
          aria-haspopup="listbox"
          aria-expanded={open}
          aria-controls={listId}
          onClick={() => setOpen(v => !v)}
          onKeyDown={e => {
            if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
              e.preventDefault()
              e.stopPropagation()
              setOpen(true)
            }
          }}
        >
          <span>{selectedLabel}</span>
          <span className="tco-select-caret" aria-hidden="true">▾</span>
        </button>
        {open && (
          <div ref={listRef} id={listId} role="listbox" aria-label={ariaLabel} className="tco-select-pop">
            {options.map((opt, index) => (
              <div key={opt.id} role="presentation" className="tco-select-row">
                <button
                  ref={el => { optionRefs.current[index] = el }}
                  type="button"
                  role="option"
                  aria-selected={opt.id === value}
                  className={opt.id === value ? 'tco-select-item active' : 'tco-select-item'}
                  onClick={() => {
                    onChange(opt.id)
                    close(true)
                  }}
                >
                  {opt.label}
                </button>
                {onPreview && opt.id !== 'none' && (
                  <button type="button" tabIndex={-1} className="tco-select-play" title="Play"
                    aria-label={`Play ${opt.label}`} onClick={() => onPreview(opt.id)}
                    // The focus stays on the option, for the arrow keys.
                    onMouseDown={e => e.preventDefault()}>
                    <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10" fill="currentColor">
                      <path d="M2 1v8l7-4z" />
                    </svg>
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  )
}

/** Ends the capture of the last button that started one. Rust has a single capture for all of them. */
let endCurrent: (() => void) | null = null

let lastRequest: Promise<unknown> = Promise.resolve()

/** Rust refuses a request while another one runs. */
function inOrder<T>(request: () => Promise<T>): Promise<T> {
  const result = lastRequest.then(request)
  lastRequest = result.catch(() => {})
  return result
}

export function ShortcutButton({
  target,
  label,
  keybind,
  status,
  onCommit,
}: {
  target: BindingTarget
  label: string
  keybind: string
  status?: Key['status']
  onCommit: (binding: Binding) => Promise<void> | void
}) {
  const store = useStore()
  const [listening, setListening] = useState(false)
  const [pendingWarning, setPendingWarning] = useState<{ accel: string, message: string } | null>(null)
  const [error, setError] = useState<string | null>(null)
  const buttonRef = useRef<HTMLButtonElement>(null)
  const block = useReveal(error ?? pendingWarning)
  const capturing = useRef(false)

  const cancel = useCallback(
    () => store.call('binding', { kind: 'cancel' }).then(() => {}, () => {}),
    [store],
  )
  const endCapture = useCallback(() => {
    setListening(false)
    if (!capturing.current) return
    capturing.current = false
    void inOrder(cancel)
  }, [cancel])

  useEffect(() => endCapture, [endCapture])

  async function startCapture() {
    setError(null)
    setPendingWarning(null)
    endCurrent?.()
    endCurrent = endCapture
    capturing.current = true
    try {
      await inOrder(() => store.call('binding', { kind: 'begin', action: target }))
    } catch (err) {
      capturing.current = false
      setError(formatFault(err))
      return
    }
    if (capturing.current) setListening(true)
  }

  async function submitBinding(accel: string, accepted: boolean) {
    setError(null)
    setPendingWarning(null)
    setListening(false)
    capturing.current = false
    try {
      await inOrder(async () => {
        try {
          await onCommit({ action: target, keybind: accel, accepted })
        } catch (err) {
          await cancel()
          throw err
        }
      })
    } catch (err) {
      if (isFault(err) && err.code === 'warning' && !accepted) {
        const message = gameReservedWarning(accel) ?? formatFault(err)
        setPendingWarning({ accel, message })
      } else {
        setError(formatFault(err))
      }
    }
  }

  useEffect(() => {
    if (!listening) return
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault()
      e.stopPropagation()
      if (e.key === 'Escape') {
        void submitBinding('', false)
        return
      }
      const accel = accelFromEvent(e, store.get()!.state.build.platform === 'windows')
      if (!accel) return
      const warning = gameReservedWarning(accel)
      if (warning) {
        endCapture()
        setPendingWarning({ accel, message: warning })
        return
      }
      void submitBinding(accel, false)
    }
    const onBlur = () => endCapture()
    const onPointerDown = ({ target }: PointerEvent) => {
      if (!buttonRef.current!.contains(target as Node)) endCapture()
    }
    window.addEventListener('keydown', onKeyDown, true)
    window.addEventListener('pointerdown', onPointerDown, true)
    window.addEventListener('blur', onBlur)
    return () => {
      window.removeEventListener('pointerdown', onPointerDown, true)
      window.removeEventListener('keydown', onKeyDown, true)
      window.removeEventListener('blur', onBlur)
    }
  }, [listening])

  return (
    <div ref={block} className="tco-kbblock">
      <div className="tco-kbrow">
        <span className="tco-kb-lbl">
          {label}
          {keybind && (status === 'conflicting' || status === 'unavailable') && (
            <span className="tco-badge">{status}</span>
          )}
        </span>
        <button
          ref={buttonRef}
          type="button"
          className={listening ? 'tco-kbbtn listening' : 'tco-kbbtn'}
          aria-label={`${label} shortcut: ${listening ? 'listening for key' : prettyAccel(keybind)}`}
          aria-pressed={listening}
          onClick={() => (listening ? endCapture() : void startCapture())}
        >
          {listening ? 'Press keys or Esc to clear…' : prettyAccel(keybind)}
        </button>
      </div>
      {pendingWarning && (
        <div className="tco-inline-warn" role="alert">
          <p>{pendingWarning.message}</p>
          <div className="tco-inline-actions">
            <button
              type="button"
              className="tco-btn"
              onClick={() => void submitBinding(pendingWarning.accel, true)}
            >
              Bind anyway
            </button>
            <button
              type="button"
              className="tco-btn"
              onClick={() => {
                setPendingWarning(null)
                buttonRef.current?.focus()
              }}
            >
              Keep previous
            </button>
          </div>
        </div>
      )}
      {error && <div className="tco-inline-err" role="alert">{error}</div>}
    </div>
  )
}

export function ChipInput({
  label,
  placeholder,
  values,
  minLength,
  caseInsensitive,
  onChange,
}: {
  label: string
  placeholder: string
  values: string[]
  minLength: number
  caseInsensitive?: boolean
  onChange: (next: string[]) => void
}) {
  const [draft, setDraft] = useState('')
  const [tooShort, setTooShort] = useState(false)
  const row = useReveal(tooShort)
  const id = useId()

  function addDraft(): boolean {
    const trimmed = draft.trim()
    if (!trimmed) {
      setDraft('')
      return false
    }
    if ([...trimmed].length < minLength) {
      setTooShort(true)
      return false
    }
    const exists = values.some(item =>
      caseInsensitive ? item.toLowerCase() === trimmed.toLowerCase() : item === trimmed,
    )
    setDraft('')
    if (exists) return false
    onChange([...values, trimmed])
    return true
  }

  return (
    <div ref={row} className="tco-row">
      <label className="tco-lbl" htmlFor={id}>{label}</label>
      <div className="tco-chips">
        {values.map(item => (
          <span key={item} className="tco-chip">
            <span>{item}</span>
            <button
              type="button"
              className="tco-chip-x"
              aria-label={`Remove ${item}`}
              onClick={() => onChange(values.filter(v => v !== item))}
            >
              ×
            </button>
          </span>
        ))}
        <input
          id={id}
          type="text"
          className="tco-chipinput"
          value={draft}
          placeholder={placeholder}
          onChange={e => {
            setDraft(e.target.value)
            setTooShort(false)
          }}
          onKeyDown={e => {
            if (e.nativeEvent.isComposing || e.keyCode === 229) return
            if (e.key === 'Enter' || e.key === 'Tab') {
              if (draft.trim()) {
                e.preventDefault()
                addDraft()
              }
            } else if (e.key === 'Backspace' && draft === '' && values.length > 0) {
              onChange(values.slice(0, -1))
            }
          }}
        />
      </div>
      {tooShort && <div className="tco-inline-err" role="alert">Use at least {minLength} characters.</div>}
    </div>
  )
}
