import type { Store } from '../ipc/store'
import type { Gesture } from '../ipc/types'

type Edge = Extract<Gesture, { kind: 'begin' }>['edge']
const CONTROLS = 'button, input, select, textarea, a, [role="button"], [data-no-drag]'
const DOUBLE_CLICK_MS = 400
let lastPress = 0
let active = false

export const gestureActive = () => active

export async function startGesture(store: Store, event: PointerEvent, edge: Edge) {
  const target = event.target as HTMLElement
  const { pointerId } = event
  let { screenX, screenY } = event
  let dx = 0
  let dy = 0
  let frame = 0
  let captured = false
  let ended: 'end' | 'cancel' | null = null
  const listeners = new AbortController()
  const options = { signal: listeners.signal }
  const send = (gesture: Gesture) => store.call('gesture', gesture).catch(() => null)

  function flush() {
    console.log('trial flush', Math.round(performance.now()), dx, dy)
    cancelAnimationFrame(frame)
    frame = 0
    if (!captured || (!dx && !dy)) return
    void send({ kind: 'move', dx, dy })
    dx = dy = 0
  }
  function finish(kind: 'end' | 'cancel') {
    if (ended) return
    ended = kind
    active = false
    listeners.abort()
    flush()
    if (captured) void send({ kind })
  }

  active = true
  target.setPointerCapture(pointerId)
  target.addEventListener('pointermove', move => {
    console.log('trial move', Math.round(performance.now()), Math.round(move.timeStamp), move.screenX, move.screenY)
    dx += move.screenX - screenX
    dy += move.screenY - screenY
    screenX = move.screenX
    screenY = move.screenY
    frame ||= requestAnimationFrame(flush)
  }, options)
  target.addEventListener('pointerup', () => finish('end'), options)
  target.addEventListener('lostpointercapture', () => finish('cancel'), options)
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
  const press = (event: PointerEvent) => {
    const target = event.target as Element
    if (event.button !== 0 || !target.closest('[data-drag]') || target.closest(CONTROLS)) return
    event.preventDefault()
    // A native move swallows the release, so the browser never reports a double click.
    const double = event.timeStamp - lastPress < DOUBLE_CLICK_MS
    lastPress = double ? 0 : event.timeStamp
    if (double) store.call('surface', { kind: 'toggleMaximize' }).catch(() => null)
    else void startGesture(store, event, 'drag')
  }
  document.addEventListener('pointerdown', press)
  return () => document.removeEventListener('pointerdown', press)
}
