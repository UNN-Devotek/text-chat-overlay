import type { Id, Row } from '../ipc/types'
import { oneLine } from './text'

export type Thread = { peer: string, last: Row, unread: number, preview: string }

/** One thread per exact name, newest first. */
export function threads(rows: Row[], unread: Id[]): Thread[] {
  const keys = new Set(unread)
  const byPeer = new Map<string, Thread>()
  for (const row of rows) {
    if (row.channel !== 8 || !row.peer) continue
    const { peer } = row
    const count = (byPeer.get(peer)?.unread ?? 0) + (keys.has(row.key) ? 1 : 0)
    const preview = `${row.sender === peer ? peer : 'You'}: ${oneLine(row)}`
    byPeer.delete(peer)
    byPeer.set(peer, { peer, last: row, unread: count, preview })
  }
  return [...byPeer.values()].reverse()
}

/** Matches the name and every message of the thread, including the name before a preview. */
export function searchThreads(all: Thread[], rows: Row[], query: string): Thread[] {
  const wanted = query.trim().toLowerCase()
  if (!wanted) return all
  const matches = new Set(rows
    .filter(row => row.channel === 8 && oneLine(row).toLowerCase().includes(wanted)).map(row => row.peer))
  return all.filter(({ peer, preview }) =>
    matches.has(peer) || peer.toLowerCase().includes(wanted) || preview.toLowerCase().includes(wanted))
}
