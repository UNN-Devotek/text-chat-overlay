import type { Row } from '../ipc/types'

export const plainText = (row: Row) => row.spans.map(span =>
  span.kind === 'text' ? span.value : span.kind === 'link' ? span.url : '\n').join('')

export const oneLine = (row: Row) => plainText(row).replace(/\s+/g, ' ').trim()

const MENTION = /(@[A-Za-z0-9_.-]{2,32})/

/** Odd items are mention tokens. */
export const splitMentions = (text: string) => text.split(MENTION)

/** Distinct senders of public rows, newest first. */
export function recentSenders(rows: Row[], query: string, limit: number): string[] {
  const wanted = query.toLowerCase()
  const names = new Set<string>()
  for (let i = rows.length - 1; i >= 0 && names.size < limit; i--) {
    const { sender, channel } = rows[i]
    if (sender && channel !== 2 && channel !== 8 && sender.toLowerCase().startsWith(wanted)) names.add(sender)
  }
  return [...names]
}
