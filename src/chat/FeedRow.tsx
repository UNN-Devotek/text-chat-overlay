import { Fragment, memo, type CSSProperties, type KeyboardEvent, type MouseEvent } from 'react'
import type { ChatSpan, Row } from '../ipc/types'
import { selectedText } from '../shell/TextMenu'
import { ALERT, NAMES } from './channels'
import { readable, type Palette } from './contrast'
import { Letters } from './Letters'
import { splitMentions } from './text'
import { timeText } from './time'
import { isOwnWhisper, speaker, visibleName } from './whispers'

/** Stays the same object while the feed is mounted, so that rows never render again without a change. */
export type RowActions = {
  openChannel: (id: number) => void
  mention: (name: string) => void
  openLink: (key: string, span: number) => void
  menu: (row: Row, x: number, y: number) => void
}
type Props = {
  row: Row, chip: string, nameColor: string | readonly string[] | null, palette: Palette, timestamps: '12h' | '24h' | null, actions: RowActions
  /** Shows the moderator tag if the relay sent none. */
  moderator: boolean
}

export const tint = (color: string) => ({ '--tint': color }) as CSSProperties

const onKeys = (run: () => void) => (event: KeyboardEvent) => {
  if (event.key !== 'Enter' && event.key !== ' ') return
  event.preventDefault()
  run()
}

/** As the relay sends it for other moderators. */
const MODERATOR = { tag: '[MOD]', tagColor: '#2973d4' }
const MARKS = ['bold', 'italic', 'underline'] as const
const DONOR_TAGS = [...'¬»¹´«µ·¸º']
const DONOR_TAG = new RegExp(`([${DONOR_TAGS.join('')}])`)

function Flair({ tag }: { tag: string }) {
  const index = DONOR_TAGS.indexOf(tag)
  if (index < 0) return tag
  const position = index * 100 / (DONOR_TAGS.length - 1)
  return <span className="donor" role="img" aria-label={`Donor ${index + 1}`} style={{ maskPosition: `${position}% 0` }} />
}

/** The relay writes its own messages for the font of the mod, which draws these characters as icons. */
const withIcons = (text: string) => text.split(DONOR_TAG).map((part, i) => i % 2 ? <Flair key={i} tag={part} /> : part)

function Span({ span, palette, icons, open }: { span: ChatSpan, palette: Palette, icons: boolean, open: () => void }) {
  if (span.kind === 'break') return <br />
  if (span.kind === 'link') {
    return <span role="link" tabIndex={0} className="link" title={span.url} onClick={open} onKeyDown={onKeys(open)}>{span.label}</span>
  }
  const mention = tint(palette.mention)
  const text = splitMentions(span.value).map((part, i) =>
    i % 2 ? <b key={i} className="mention tint" style={mention}>{part}</b> : icons ? <Fragment key={i}>{withIcons(part)}</Fragment> : part)
  if (!span.style) return text
  const { color, ...marks } = span.style
  const className = [...MARKS.filter(mark => marks[mark]), ...color ? ['tint'] : []].join(' ')
  const style = color === 'mention' ? mention : color ? tint(readable(color.rgb, palette)) : undefined
  return <span className={className} style={style}>{text}</span>
}

export const FeedRow = memo(function FeedRow({ row, chip, nameColor, palette, timestamps, actions, moderator }: Props) {
  const { key, channel, sender, msgColor, spans } = row
  const { tag, tagColor } = !row.tag && moderator ? MODERATOR : row
  const time = timestamps && timeText(row.timestamp, timestamps)
  const name = speaker(row)
  const stops = Array.isArray(nameColor) ? nameColor as readonly string[] : []
  const nameTint = tint(readable(typeof nameColor === 'string' ? nameColor : stops[0] ?? null, palette))
  const label = stops.length > 1 ? <><Letters text={name} stops={stops} palette={palette} />:</> : `${name}:`
  const insert = () => actions.mention(isOwnWhisper(row) ? visibleName(row.peer!) : sender)
  // The click that ends a selection does not count.
  const press = () => { if (!selectedText()) insert() }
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
      {tag && <span className="tag tint" style={tint(readable(tagColor, palette))}><Flair tag={tag} /></span>}
      {sender && (channel === 2
        ? <b className="sender tint" style={nameTint}>{label}</b>
        : <b role="button" tabIndex={0} className="sender name tint" style={nameTint}
          onClick={press} onKeyDown={onKeys(insert)}>{label}</b>)}
      <span className={msgColor ? 'body tint' : 'body'} style={msgColor ? tint(readable(msgColor, palette)) : undefined}>
        {spans.map((span, i) => <Span key={i} span={span} palette={palette} icons={channel === ALERT} open={() => actions.openLink(key, i)} />)}
      </span>
    </div>
  )
})
