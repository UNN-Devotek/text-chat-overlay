import { RangeProbe } from '../ipc/Probes'
import { useMemo, useRef } from 'react'
import { useProjection } from '../ipc/store'
import type { Id, Row, View } from '../ipc/types'
import { ALERT, PM, channelColor, layoutOf, rowsOf } from './channels'
import { readable, usePalette } from './contrast'
import { FeedRow, type RowActions } from './FeedRow'
import { isOwnWhisper } from './whispers'
import { useOwnName } from './moderation'
import { useFeedScroll } from './useFeedScroll'

type Props = { view: View, actions: RowActions, center: Id | null, onCentered: () => void }

/** Mount with a key per view, so that every view opens at its newest row. */
export function Feed({ view, actions, center, onCentered }: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const all = useProjection(({ rows }) => rows)
  const layout = useProjection(({ state }) => layoutOf(state))
  const revealed = useProjection(({ state }) => state.chat.revealed)
  const { showTimestamps, timestampFormat } = useProjection(({ state }) => state.preferences.appearance)
  // The relay names a moderator in `connected`, but sends the echo of their messages without a tag.
  const moderator = useProjection(({ state }) => state.session.moderator)
  const ownName = useOwnName()
  const palette = usePalette()
  const rows = useMemo(() => rowsOf(all, view, layout, revealed), [all, view, layout, revealed])
  const colors = useMemo(() => Array.from({ length: 9 }, (_, id) =>
    readable(channelColor(id, layout), palette)), [layout, palette])
  const { range: [start, end], heights, hasUnseen, showNewest } = useFeedScroll(ref, rows, center, onCentered)
  const isOwn = ({ channel, sender }: Row) => channel !== ALERT && sender.toLowerCase() === ownName
  return <>
    <div ref={ref} className="feed" role="log" aria-label="Messages" tabIndex={0}>
      {import.meta.env.MODE === 'perf-probes' && <RangeProbe rows={rows} start={start} end={end} />}
      <div>
        {!rows.length && (
          <p className="empty">{view.kind === 'whisper' ? 'No Private Messages Yet...' : 'No Radio Signals Detected...'}</p>
        )}
        <div style={{ height: heights.sum(rows, 0, start) }} />
        {rows.slice(start, end).map(row => (
          <FeedRow key={row.key} row={row} chip={colors[row.channel]} palette={palette} actions={actions}
            nameColor={row.color ?? (isOwn(row) && !isOwnWhisper(row) ? palette.ownName : palette.otherNames)}
            moderator={moderator && row.channel !== PM && isOwn(row)}
            timestamps={showTimestamps ? timestampFormat : null} />
        ))}
        <div style={{ height: heights.sum(rows, end, rows.length) }} />
      </div>
    </div>
    {hasUnseen && (
      <div className="newest">
        <button type="button" className="jump button" onClick={showNewest}>New messages ↓</button>
      </div>
    )}
  </>
}
