import { useCallback, useEffect, useLayoutEffect, useReducer, useRef, useState, type RefObject } from 'react'
import { useStore } from '../ipc/store'
import type { Id, Row } from '../ipc/types'
import { MOUNTED, compareKeys, createHeights, mountedRange, shiftedStart } from './feedWindow'

const NEAR_BOTTOM = 80
/** With a scaled display the browser stops up to a physical pixel before the end. */
const AT_END = 2
const GESTURE_MS = 800
const RETRY_MS = [16, 120, 350]
const UP_KEYS = ['ArrowUp', 'PageUp', 'Home']
const DOWN_KEYS = ['ArrowDown', 'PageDown', 'End', ' ']

type RowAnchor = { key: Id, top: number, scroll: number }

const rowsIn = (feed: HTMLElement) => [...feed.querySelectorAll<HTMLElement>('[data-key]')]
const belowView = (feed: HTMLElement) => feed.scrollHeight - feed.scrollTop - feed.clientHeight

/**
 * Follows the newest rows, or keeps the first visible row in place while the player reads.
 * Layout changes and this hook also produce scroll events, and those never end following.
 */
export function useFeedScroll(ref: RefObject<HTMLDivElement | null>, rows: Row[], center: Id | null, onCentered: () => void) {
  const store = useStore()
  const [heights] = useState(createHeights)
  const [first, setFirst] = useState<Id | null>(null)
  /** The newest row when the player left the end. */
  const [seen, setSeen] = useState<Id | null>(null)
  const [, refresh] = useReducer((count: number) => count + 1, 0)
  const range = mountedRange(rows, first)
  const anchor = useRef<RowAnchor | null>(null)
  const written = useRef<number | null>(null)
  const latest = useRef({ rows, range, first })
  latest.current = { rows, range, first }

  const read = useCallback((start: number) => {
    const { rows, first } = latest.current
    if (rows.length && first === null) setSeen(rows.at(-1)!.key)
    if (rows.length) setFirst(latest.current.first = rows[start].key)
  }, [])

  const measure = useCallback((feed: HTMLElement) => {
    rowsIn(feed).forEach(row => heights.set(row.dataset.key!, row.offsetHeight))
  }, [heights])

  const record = useCallback((feed: HTMLElement) => {
    const row = rowsIn(feed).find(({ offsetTop, offsetHeight }) => offsetTop + offsetHeight > feed.scrollTop)
    anchor.current = row ? { key: row.dataset.key!, top: row.offsetTop, scroll: feed.scrollTop } : null
  }, [])

  const scrollTo = useCallback((feed: HTMLElement, top: number) => {
    feed.scrollTop = top
    written.current = feed.scrollTop
  }, [])

  const cover = useCallback((feed: HTMLElement) => {
    const { rows, range, first } = latest.current
    if (first === null) return
    const start = shiftedStart(rows, range, heights, feed.scrollTop, feed.scrollTop + feed.clientHeight)
    if (start !== null && start !== range[0]) read(start)
  }, [heights, read])

  /** Puts the held row back to its place. */
  const hold = useCallback((feed: HTMLElement) => {
    const held = anchor.current
    const row = held && rowsIn(feed).find(({ dataset }) => compareKeys(dataset.key!, held.key) >= 0)
    if (!row) {
      record(feed)
      return false
    }
    const lost = row.dataset.key === held.key ? 0 : heights.between(held.key, row.dataset.key!)
    const moved = row.offsetTop - held.top - lost
    const scroll = Math.max(0, held.scroll + moved)
    if (moved) scrollTo(feed, scroll)
    anchor.current = { key: row.dataset.key!, top: row.offsetTop, scroll }
    return moved !== 0
  }, [heights, record, scrollTo])

  const settle = useCallback((feed: HTMLElement) => {
    if (!feed.clientHeight) return
    if (latest.current.first === null) scrollTo(feed, feed.scrollHeight)
    else hold(feed)
  }, [scrollTo, hold])

  useLayoutEffect(() => {
    const feed = ref.current!
    heights.keep(rows)
    // A minimized window gives its rows no size.
    if (!feed.clientHeight) return
    settle(feed)
    measure(feed)
    cover(feed)
  }, [ref, rows, first, heights, settle, measure, cover])

  useLayoutEffect(() => {
    if (center === null) return
    const index = rows.findIndex(({ key }) => key === center)
    if (index < 0) return
    const [start, end] = range
    if (first === null && ref.current!.scrollHeight <= ref.current!.clientHeight) return onCentered()
    if (first === null || index < start || index >= end) {
      record(ref.current!)
      read(Math.max(0, index - MOUNTED / 2))
      return
    }
    const feed = ref.current!
    const row = feed.querySelector<HTMLElement>(`[data-key="${center}"]`)!
    // The effect above has asked for the rows at the old position.
    read(start)
    scrollTo(feed, row.offsetTop - (feed.clientHeight - row.offsetHeight) / 2)
    record(feed)
    onCentered()
  })

  useEffect(() => {
    const feed = ref.current!
    let gestureUntil = 0
    let pressed = false
    let dragging = false
    let width = feed.clientWidth
    let height = feed.clientHeight
    let contentHeight = feed.scrollHeight
    let top = feed.scrollTop
    let returning = false

    const reading = () => {
      if (latest.current.first !== null || feed.scrollHeight <= feed.clientHeight) return
      read(latest.current.range[0])
      record(feed)
    }
    const follow = (reach = NEAR_BOTTOM) => {
      if (belowView(feed) > reach) return false
      if (latest.current.first !== null) setFirst(latest.current.first = null)
      return true
    }
    // A feed that already is at its end sends no scroll event.
    const gesture = (up: boolean) => {
      gestureUntil = Date.now() + GESTURE_MS
      if (up) reading()
      else follow()
    }
    const scroll = () => {
      if (!feed.clientHeight) return
      // A new font size also sends a scroll event, before anything else reports the new layout.
      if (latest.current.first !== null && hold(feed)) return
      const resized = height !== feed.clientHeight || contentHeight !== feed.scrollHeight
      height = feed.clientHeight
      contentHeight = feed.scrollHeight
      returning = feed.scrollTop > top
      top = feed.scrollTop
      // The browser rounds a written position, and recording the rounded value would move the rows a little each time.
      const own = written.current !== null && Math.abs(top - written.current) < 1
      written.current = null
      const input = dragging || Date.now() < gestureUntil
      // A panel changes the layout, and WebKit can bring back a position from before the last one.
      if (!own && !input && !pressed && feed.closest('[data-panel]')) {
        const place = latest.current.first === null ? feed.scrollHeight : anchor.current?.scroll
        if (place !== undefined) scrollTo(feed, place)
        return
      }
      // A row can arrive in the same frame as a scroll by the scrollbar or by a text selection. The
      // release of a press can get lost, for example when the game takes the focus in between.
      if (!own && (input || pressed || !resized)) {
        if (returning && follow(input ? NEAR_BOTTOM : AT_END)) return
        if ((pressed || !resized) && belowView(feed) > AT_END) reading()
      }
      if (latest.current.first === null) return
      if (!own) record(feed)
      cover(feed)
    }
    const wheel = (event: WheelEvent) => { if (event.deltaY) gesture(event.deltaY < 0) }
    const key = (event: KeyboardEvent) => {
      const up = UP_KEYS.includes(event.key) || (event.key === ' ' && event.shiftKey)
      if (up || DOWN_KEYS.includes(event.key)) gesture(up)
    }
    const press = (event: PointerEvent) => {
      pressed = true
      // The content fills the feed, so only the scrollbar leaves the feed itself as the target. An
      // overlay scrollbar takes no width that could be measured.
      dragging = event.pointerType === 'touch' || event.target === feed
    }
    const release = () => {
      pressed = false
      if (!dragging) return
      dragging = false
      gestureUntil = Date.now() + GESTURE_MS
      if (returning) follow()
    }
    const resize = new ResizeObserver(() => {
      if (!feed.clientHeight) return
      const reflowed = width !== feed.clientWidth
      width = feed.clientWidth
      if (reflowed) heights.clear()
      // A feed without a scrollbar sends no scroll event that would end the reading.
      if (latest.current.first !== null && feed.scrollHeight <= feed.clientHeight) setFirst(latest.current.first = null)
      settle(feed)
      measure(feed)
      if (reflowed) refresh()
    })
    resize.observe(feed)
    resize.observe(feed.firstElementChild!)
    feed.addEventListener('scroll', scroll, { passive: true })
    feed.addEventListener('wheel', wheel, { passive: true })
    feed.addEventListener('keydown', key)
    feed.addEventListener('pointerdown', press)
    addEventListener('pointerup', release)
    addEventListener('pointercancel', release)
    // WebKit sends no pointerup after a drag of a link or of selected text.
    addEventListener('dragend', release)

    let timers: ReturnType<typeof setTimeout>[] = []
    const unsubscribe = store.onAction(({ kind }) => {
      if (kind !== 'focus') return
      setFirst(latest.current.first = null)
      timers.forEach(clearTimeout)
      timers = RETRY_MS.map(delay => setTimeout(settle, delay, feed))
    })
    return () => {
      unsubscribe()
      timers.forEach(clearTimeout)
      resize.disconnect()
      feed.removeEventListener('scroll', scroll)
      feed.removeEventListener('wheel', wheel)
      feed.removeEventListener('keydown', key)
      feed.removeEventListener('pointerdown', press)
      removeEventListener('pointerup', release)
      removeEventListener('pointercancel', release)
      removeEventListener('dragend', release)
    }
  }, [ref, store, heights, read, record, cover, scrollTo, hold, settle, measure])

  const newest = rows.at(-1)?.key
  const hasUnseen = first !== null && seen !== null && newest !== undefined && compareKeys(newest, seen) > 0
  const showNewest = () => setFirst(latest.current.first = null)
  return { range, heights, hasUnseen, showNewest }
}
