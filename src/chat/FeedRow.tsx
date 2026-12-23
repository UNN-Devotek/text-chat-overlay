import { memo, type CSSProperties, type KeyboardEvent, type MouseEvent } from 'react'
import type { ChatSpan, Row } from '../ipc/types'
import { NAMES } from './channels'
import { readable, type Palette } from './contrast'
import { splitMentions } from './text'
import { timeText } from './time'
import { isOwnWhisper, speaker, visibleName } from './whispers'

/** Stays the same object while the feed is mounted, so that rows never render again without a change. */
export type RowActions = {
  openChannel: (id: number) => void
  /** Null where the view has no composer. */
  mention: ((name: string) => void) | null
  openLink: (key: string, span: number) => void
  menu: (row: Row, x: number, y: number) => void
}
type Props = {
  row: Row, chip: string, palette: Palette, timestamps: '12h' | '24h' | null, actions: RowActions
}

export const tint = (color: string) => ({ '--tint': color }) as CSSProperties

const onKeys = (run: () => void) => (event: KeyboardEvent) => {
  if (event.key !== 'Enter' && event.key !== ' ') return
  event.preventDefault()
  run()
}

function Span({ span, open }: { span: ChatSpan, open: () => void }) {
  if (span.kind === 'break') return <br />
  if (span.kind === 'link') {
    return <span role="link" tabIndex={0} className="link" title={span.url} onClick={open} onKeyDown={onKeys(open)}>{span.label}</span>
  }
  return splitMentions(span.value).map((part, i) => i % 2 ? <b key={i} className="mention">{part}</b> : part)
}

export const FeedRow = memo(function FeedRow({ row, chip, palette, timestamps, actions }: Props) {
  const { key, channel, sender, tag, tagColor, color, spans } = row
  const time = timestamps && timeText(row.timestamp, timestamps)
  const { mention } = actions
  const name = speaker(row)
  const insert = () => mention?.(isOwnWhisper(row) ? visibleName(row.peer!) : sender)
  const openMenu = (event: MouseEvent) => {
    event.preventDefault()
    actions.menu(row, event.clientX, event.clientY)
  }
  return (
    <div className={`row${row.mention || row.keyword ? ' row-marked' : ''}`} data-key={key} onContextMenu={openMenu}>
      {channel !== 8 && (channel === 2
        ? <span className="chip tint" style={tint(chip)}>[{NAMES[channel]}]</span>
        : <button type="button" className="chip tint" tabIndex={-1} style={tint(chip)}
          onClick={() => actions.openChannel(channel)}>[{NAMES[channel]}]</button>)}
      {time && <time className="time">{time}</time>}
      {tag && <span className="tag tint" style={tint(readable(tagColor, palette))}>[{tag}]</span>}
      {sender && (channel === 2 || !mention
        ? <b className="sender tint" style={tint(readable(color, palette))}>{name}:</b>
        : <b role="button" tabIndex={0} className="sender name tint" style={tint(readable(color, palette))}
          onClick={insert} onKeyDown={onKeys(insert)}>{name}:</b>)}
      <span className="body">
        {spans.map((span, i) => <Span key={i} span={span} open={() => actions.openLink(key, i)} />)}
      </span>
    </div>
  )
})
