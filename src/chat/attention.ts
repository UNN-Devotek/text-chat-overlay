import type { Id, Row } from '../ipc/types'

export type Counts = Map<number, { count: number, oldest: Id }>

/** Unseen mentions of every channel, with the oldest row as the target of a badge. */
export function mentionCounts(rows: Row[], mentions: Id[]): Counts {
  const keys = new Set(mentions)
  const counts: Counts = new Map()
  for (const { key, channel } of rows) {
    if (!keys.has(key)) continue
    const entry = counts.get(channel)
    if (entry) entry.count++
    else counts.set(channel, { count: 1, oldest: key })
  }
  return counts
}

export const total = (counts: Counts, channels: number[]) =>
  channels.reduce((sum, id) => sum + (counts.get(id)?.count ?? 0), 0)

export const badge = (count: number) => count > 9 ? '9+' : String(count)
