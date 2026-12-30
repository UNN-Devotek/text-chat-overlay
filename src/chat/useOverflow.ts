import { useLayoutEffect, useRef, useState } from 'react'

/** Indices of the tabs that do not fit. The active tab always stays, and the others leave from the end. */
export function overflowing(widths: number[], active: number, room: number, more: number): number[] {
  if (widths.reduce((sum, width) => sum + width, 0) <= room) return []
  let left = room - more - widths[active]
  let full = false
  return widths.flatMap((width, index) => {
    if (index === active) return []
    full ||= width > left
    left -= width
    return full ? [index] : []
  })
}

// The browser rounds the width of a zoomed list down.
const ROUNDING = 0.5

/** The list holds one element for each tab, then the button that opens the collapsed ones. */
export function useOverflow(tabs: string, active: number) {
  const list = useRef<HTMLDivElement>(null)
  const [collapsed, setCollapsed] = useState<number[]>([])
  useLayoutEffect(() => {
    const element = list.current!
    const children = [...element.children]
    const measure = () => {
      const widths = children.map(child => child.getBoundingClientRect().width)
      const more = widths.pop()!
      const next = overflowing(widths, active, element.getBoundingClientRect().width + ROUNDING, more)
      setCollapsed(last => last.join() === next.join() ? last : next)
    }
    measure()
    const observer = new ResizeObserver(measure)
    for (const target of [element, ...children]) observer.observe(target)
    return () => observer.disconnect()
  }, [tabs, active])
  return { list, collapsed }
}
