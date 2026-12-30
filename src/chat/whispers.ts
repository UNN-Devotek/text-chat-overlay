import type { Id, Row } from '../ipc/types'
import { oneLine } from './text'

const DIRECTIONAL = /[\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/g

/** A peer keeps the directional controls that Rust removes from the sender. Replies need them. */
export const visibleName = (peer: string) => peer.replace(DIRECTIONAL, '')

export const isOwnWhisper = ({ sender, peer }: Row) => peer !== null && sender !== visibleName(peer)

/** An own whisper names its recipient. The relay writes the sender of its alerts in capitals. */
export function speaker(row: Row): string {
  if (isOwnWhisper(row)) return `to ${visibleName(row.peer!)}`
  return row.channel === 2 && row.sender === 'SYSTEM' ? 'System' : row.sender
}

export type Thread = { peer: string, last: Row, unread: number, preview: string }

/** One thread per exact name, newest first. */
export function threads(rows: Row[], unread: Id[]): Thread[] {
  const keys = new Set(unread)
  const byPeer = new Map<string, Thread>()
  for (const row of rows) {
    if (row.channel !== 8 || !row.peer) continue
    const { peer } = row
    const count = (byPeer.get(peer)?.unread ?? 0) + (keys.has(row.key) ? 1 : 0)
    const preview = `${speaker(row)}: ${oneLine(row)}`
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
    matches.has(peer) || visibleName(peer).toLowerCase().includes(wanted) || preview.toLowerCase().includes(wanted))
}
