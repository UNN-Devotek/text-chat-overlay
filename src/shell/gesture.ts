import type { Store } from '../ipc/store'
import type { Gesture } from '../ipc/types'

type Edge = Extract<Gesture, { kind: 'begin' }>['edge']
const CONTROLS = 'button, input, select, textarea, a, [role="button"], [data-no-drag]'
const DOUBLE_CLICK_MS = 400
let current: { pointerId: number; finish: (kind: 'end' | 'cancel') => void } | null = null

export const gestureActive = () => current !== null

/** Rust reads the pointer itself. The page only tells it when the pointer moved. */
export async function startGesture(store: Store, event: PointerEvent, edge: Edge) {
  const { pointerId } = event
  if (current && current.pointerId !== pointerId) return
  // The browser never reported the release of the last press.
  current?.finish('cancel')
  const target = event.target as HTMLElement
  let moved = false
  let frame = 0
  let captured = false
  let ended: 'end' | 'cancel' | null = null
  const listeners = new AbortController()
  const options = { signal: listeners.signal }
  const send = (gesture: Gesture) => store.call('gesture', gesture).catch(() => null)

  function flush() {
    cancelAnimationFrame(frame)
    frame = 0
    if (!captured || !moved) return
    moved = false
    void send({ kind: 'move' })
  }
  function finish(kind: 'end' | 'cancel') {
    if (ended) return
    ended = kind
    current = null
    listeners.abort()
    flush()
    if (captured) void send({ kind })
  }

  current = { pointerId, finish }
  target.setPointerCapture(pointerId)
  target.addEventListener('pointermove', event => {
    if (event.pointerId !== pointerId) return
    moved = true
    frame ||= requestAnimationFrame(flush)
  }, options)
  target.addEventListener('pointerup', event => {
    if (event.pointerId === pointerId) finish('end')
  }, options)
  const cancel = (event: PointerEvent) => {
    if (event.pointerId === pointerId) finish('cancel')
  }
  target.addEventListener('pointercancel', cancel, options)
  // A removed target loses its capture on the document.
  document.addEventListener('lostpointercapture', cancel, options)
  addEventListener('blur', () => finish('cancel'), options)

  const mode = await send({ kind: 'begin', edge })
  if (mode === 'captured') {
    captured = true
    if (!ended) return
    flush()
    void send({ kind: ended })
  } else {
    finish('cancel')
    if (target.hasPointerCapture(pointerId)) target.releasePointerCapture(pointerId)
  }
}

/** Moves the window from any `data-drag` area, and maximizes it on a double click. */
export function observeDrag(store: Store) {
  let lastPress: number | null = null
  const press = (event: PointerEvent) => {
    const target = event.target as Element
    if (event.button !== 0 || !target.closest('[data-drag]') || target.closest(CONTROLS)) return
    event.preventDefault()
    // A native move swallows the release, so the browser never reports a double click.
    const double = lastPress !== null && event.timeStamp - lastPress < DOUBLE_CLICK_MS
    lastPress = double ? null : event.timeStamp
    if (double) store.call('surface', { kind: 'toggleMaximize' }).catch(() => null)
    else void startGesture(store, event, 'drag')
  }
  document.addEventListener('pointerdown', press)
  return () => document.removeEventListener('pointerdown', press)
}
