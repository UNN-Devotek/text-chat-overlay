import { useMemo, useState } from 'react'
import { useProjection } from '../ipc/store'
import { Badge } from './MainTabs'
import { recentSenders } from './text'
import { timeText } from './time'
import { searchThreads, threads, visibleName } from './whispers'

const SUGGESTED = 4

export function Inbox({ onOpen }: { onOpen: (peer: string) => void }) {
  const rows = useProjection(projection => projection.rows)
  const unread = useProjection(({ state }) => state.chat.unread)
  const format = useProjection(({ state }) => state.preferences.appearance.timestampFormat)
  const [query, setQuery] = useState('')
  const all = useMemo(() => threads(rows, unread), [rows, unread])
  const found = searchThreads(all, rows, query)
  const name = query.trim()
  const known = new Set(all.map(({ peer }) => peer))
  const starts = name
    ? [...new Set([name, ...recentSenders(rows, name, SUGGESTED)])].filter(peer => !known.has(peer)) : []
  return (
    <div className="inbox">
      <input className="search" data-inbox-search="" type="text" placeholder="Type to search..." aria-label="Search whispers or type a player name"
        value={query} onChange={({ target }) => setQuery(target.value)} />
      <div className="threads">
        {found.map(({ peer, last, unread, preview }) => (
          <button key={peer} type="button" className="thread" onClick={() => onOpen(peer)}>
            <span className="thread-top">
              <b>{visibleName(peer)}</b>
              <Badge count={unread} label={`${unread} unread`} />
              <time>{timeText(last.timestamp, format)}</time>
            </span>
            <span className="thread-preview">{preview}</span>
          </button>
        ))}
        {starts.map(peer => (
          <button key={peer} type="button" className="thread" onClick={() => onOpen(peer)}>
            New whisper to <b>{visibleName(peer)}</b>
          </button>
        ))}
        {!found.length && !starts.length && <p className="empty">No Private Messages Yet...</p>}
      </div>
    </div>
  )
}
