import { useCallback, useEffect, useRef, useState, type PointerEvent } from 'react'
import { visualRect } from '../shell/geometry'

const THRESHOLD = 5

export type Drop = { target: number, side: 'before' | 'after' }

/** Reorders the children that carry `data-tab` and suppresses the click that ends a drag. */
export function useTabDrag(tabs: number[], onMove: (source: number, target: number) => void) {
  const [drop, setDrop] = useState<Drop | null>(null)
  const drag = useRef<{ source: number, x: number, moved: boolean } | null>(null)
  const suppress = useRef(false)

  const cancel = useCallback(() => {
    drag.current = null
    setDrop(null)
  }, [])
  const scope = tabs.join()
  useEffect(() => cancel, [cancel, scope])
  useEffect(() => {
    const escape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || !drag.current?.moved) return
      event.stopImmediatePropagation()
      cancel()
    }
    document.addEventListener('keydown', escape, true)
    return () => document.removeEventListener('keydown', escape, true)
  }, [cancel])

  const targetAt = (row: HTMLElement, x: number): Drop | null => {
    const source = drag.current!.source
    const over = [...row.querySelectorAll<HTMLElement>('[data-tab]')].find(tab => {
      const { left, right } = visualRect(tab)
      return x >= left && x <= right
    })
    const target = Number(over?.dataset.tab ?? source)
    if (target === source) return null
    return { target, side: tabs.indexOf(target) > tabs.indexOf(source) ? 'after' : 'before' }
  }

  return {
    drop,
    /** True once after a drag, so that its click does not select a tab. */
    dragged() {
      const value = suppress.current
      suppress.current = false
      return value
    },
    handlers: {
      onPointerDown(event: PointerEvent<HTMLElement>) {
        const tab = (event.target as Element).closest<HTMLElement>('[data-tab]')
        suppress.current = false
        if (event.button !== 0 || !tab) return
        drag.current = { source: Number(tab.dataset.tab), x: event.clientX, moved: false }
      },
      onPointerMove(event: PointerEvent<HTMLElement>) {
        const current = drag.current
        // The release can happen outside the window before the drag captures the pointer.
        if (current && !(event.buttons & 1)) return cancel()
        if (!current || (!current.moved && Math.abs(event.clientX - current.x) < THRESHOLD)) return
        if (!current.moved) event.currentTarget.setPointerCapture(event.pointerId)
        current.moved = true
        setDrop(targetAt(event.currentTarget, event.clientX))
      },
      onPointerUp(event: PointerEvent<HTMLElement>) {
        const current = drag.current
        if (!current?.moved) return cancel()
        suppress.current = true
        const drop = targetAt(event.currentTarget, event.clientX)
        cancel()
        if (drop) onMove(current.source, drop.target)
      },
      onPointerCancel: cancel,
      onLostPointerCapture: cancel,
    },
  }
}
