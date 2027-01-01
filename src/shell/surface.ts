import { createContext, useContext, useLayoutEffect, type RefObject } from 'react'
import type { Store } from '../ipc/store'
import type { Measurement, Rect } from '../ipc/types'
import { chatElement, isEditable, visualRect } from './geometry'

/** For a window that is hidden while its page counts as visible. */
const NO_FRAME_MS = 100

export type Layer = 'popup' | 'menu' | 'picker'

/** Reports the visible rectangles of the window and knows its open popups. */
export function createSurface(store: Store) {
  const layers = new Map<HTMLElement, Layer>()
  let frame = 0
  let fallback: ReturnType<typeof setTimeout>
  let sent = ''
  let stripHeight = Infinity

  function clip(element: Element): Rect | null {
    const rect = visualRect(element)
    const x = Math.max(0, rect.left)
    const y = Math.max(0, rect.top)
    const width = Math.min(innerWidth, rect.right) - x
    const height = Math.min(innerHeight, stripHeight, rect.bottom) - y
    return width > 0 && height > 0 ? { x, y, width, height } : null
  }

  function context(): Measurement['context'] {
    const open = [...layers.values()]
    if (open.includes('picker')) return 'picker'
    if (open.includes('menu')) return 'menu'
    return isEditable(document.activeElement) ? 'editor' : 'normal'
  }

  function cancel() {
    cancelAnimationFrame(frame)
    clearTimeout(fallback)
    frame = 0
  }

  function send() {
    cancel()
    const chat = chatElement()
    const projection = store.get()
    if (!chat || !projection) return
    const measurement: Measurement = {
      generation: projection.state.window.generation, width: innerWidth, height: innerHeight,
      regions: [chat, ...layers.keys()].map(clip).filter(rect => rect !== null), context: context(),
    }
    const next = JSON.stringify(measurement)
    if (next === sent) return
    sent = next
    store.call('layout', measurement).catch(() => { sent = '' })
  }

  // A hidden page draws no frames, but Rust shows the window only after its first measurement.
  const request = () => {
    if (!chatElement()) return
    if (document.hidden) return send()
    if (frame) return
    frame = requestAnimationFrame(send)
    fallback = setTimeout(send, NO_FRAME_MS)
  }

  return {
    request,
    resend() {
      sent = ''
      request()
    },
    /** `Infinity` while the window is not collapsed. */
    limit(height: number) {
      stripHeight = height
      request()
    },
    open(element: HTMLElement, layer: Layer) {
      layers.set(element, layer)
      request()
      return () => {
        layers.delete(element)
        request()
      }
    },
    isTop: (element: HTMLElement) => [...layers.keys()].at(-1) === element,
    hasLayers: () => layers.size > 0,
    observe() {
      const chat = chatElement()
      if (!chat) return
      const resize = new ResizeObserver(request)
      resize.observe(chat)
      const unwatch = store.watch(request)
      addEventListener('resize', request)
      document.addEventListener('focusin', request)
      document.addEventListener('focusout', request)
      request()
      return () => {
        resize.disconnect()
        unwatch()
        removeEventListener('resize', request)
        document.removeEventListener('focusin', request)
        document.removeEventListener('focusout', request)
        cancel()
      }
    },
  }
}

export type Surface = ReturnType<typeof createSurface>
export type Shell = { surface: Surface, notify: (text: string) => void, report: (fault: unknown) => void }
export const ShellContext = createContext<Shell | null>(null)

export function useShell(): Shell {
  const shell = useContext(ShellContext)
  if (!shell) throw new Error('Missing shell')
  return shell
}

export function useLayer(ref: RefObject<HTMLElement | null>, layer: Layer) {
  const { surface } = useShell()
  useLayoutEffect(() => ref.current ? surface.open(ref.current, layer) : undefined, [surface, ref, layer])
}
