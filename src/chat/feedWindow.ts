import type { Id, Row } from '../ipc/types'

export const PAGE = 100
export const MOUNTED = 300
const TYPICAL_HEIGHT = 20

export const compareKeys = (a: Id, b: Id) => a.length - b.length || (a < b ? -1 : a > b ? 1 : 0)

/** `first` is null while the feed follows the newest rows. */
export function mountedRange(rows: Row[], first: Id | null): [start: number, end: number] {
  if (first === null) return [Math.max(0, rows.length - PAGE), rows.length]
  const found = rows.findIndex(({ key }) => compareKeys(key, first) >= 0)
  const start = found < 0 ? Math.max(0, rows.length - MOUNTED) : found
  return [start, Math.min(rows.length, start + MOUNTED)]
}

/** Remembers measured rows, so that spacers can replace the rows that are not mounted. */
export function createHeights() {
  const heights = new Map<Id, number>()
  const of = ({ key }: Row) => heights.get(key) ?? TYPICAL_HEIGHT
  return {
    set: (key: Id, height: number) => void heights.set(key, height),
    clear: () => heights.clear(),
    sum(rows: Row[], start: number, end: number) {
      let total = 0
      for (let i = start; i < end; i++) total += of(rows[i])
      return total
    },
    indexAt(rows: Row[], offset: number) {
      let top = 0
      const index = rows.findIndex(row => (top += of(row)) > offset)
      return index < 0 ? rows.length - 1 : index
    },
    /** Height of the removed rows from `from` up to the surviving row `to`. */
    between(from: Id, to: Id) {
      let total = 0
      for (const [key, height] of heights) {
        if (compareKeys(key, from) >= 0 && compareKeys(key, to) < 0) total += height
      }
      return total
    },
    keep(rows: Row[]) {
      if (heights.size <= rows.length) return
      const keys = new Set(rows.map(({ key }) => key))
      for (const key of heights.keys()) if (!keys.has(key)) heights.delete(key)
    },
  }
}
export type Heights = ReturnType<typeof createHeights>

/** The first row to mount so that the viewport is covered, or null when it already is. */
export function shiftedStart(
  rows: Row[], [start, end]: [number, number], heights: Heights, top: number, bottom: number,
): number | null {
  const above = heights.sum(rows, 0, start)
  if (start > 0 && top < above + 60) {
    return Math.max(0, Math.min(start - PAGE, heights.indexAt(rows, top) - PAGE))
  }
  const mountedBottom = above + heights.sum(rows, start, end)
  if (end < rows.length && bottom > mountedBottom - 60) {
    const next = Math.max(end + PAGE, heights.indexAt(rows, bottom) + PAGE)
    return Math.max(start, Math.min(rows.length, next) - MOUNTED)
  }
  return null
}
