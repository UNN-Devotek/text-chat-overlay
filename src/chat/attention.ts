import type { Id, Row } from '../ipc/types'
import { CLAN } from './channels'

export type Counts = Map<number, { count: number, oldest: Id }>

/** Unseen mentions of every channel, with the oldest row as the jump target. */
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

function largest(counts: Counts, channels: number[]): Id | null {
  let best: { count: number, oldest: Id } | undefined
  for (const id of channels) {
    const entry = counts.get(id)
    if (entry && entry.count > (best?.count ?? 0)) best = entry
  }
  return best?.oldest ?? null
}

/** The main tab with most mentions first, then its channel with most mentions. Ties follow display order. */
export function jumpTarget(counts: Counts, tabs: number[]): Id | null {
  return total(counts, tabs) >= total(counts, [CLAN]) ? largest(counts, tabs) : largest(counts, [CLAN])
}

export const badge = (count: number) => count > 9 ? '9+' : String(count)
