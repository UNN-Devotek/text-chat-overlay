import {
  useCallback, useEffect, useImperativeHandle, useLayoutEffect, useReducer, useRef, useState, type KeyboardEvent, type Ref,
} from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { Submission, View } from '../ipc/types'
import { visualRect } from '../shell/geometry'
import type { Anchor } from '../shell/Popup'
import { useShell } from '../shell/surface'
import { NAMES, blockedReason, channelColor, layoutOf, limitOf } from './channels'
import { readable, usePalette } from './contrast'
import { keyOf, useDraft, useDrafts } from './drafts'
import { emojisIn } from './emoji'
import { EmojiPicker } from './EmojiPicker'
import { tint } from './FeedRow'
import { alarmFrom, mentionInsert, replyText, suggest, warnFrom, type Suggestion } from './suggestions'
import { SuggestionList } from './SuggestionList'
import { visibleName } from './whispers'

const MAX_HEIGHT = 90

export type ComposerHandle = { mention: (name: string) => void, reply: (name: string) => void }
type Props = {
  view: Extract<View, { kind: 'channel' | 'whisper' }>
  ref: Ref<ComposerHandle>
  onResult: (result: Submission) => void
  onEmoji: (emoji: string) => void
}

/** Edits through the browser keep the undo history. */
function replaceSelection(input: HTMLTextAreaElement, text: string) {
  input.focus({ preventScroll: true })
  if (document.execCommand?.('insertText', false, text)) return
  input.setRangeText(text, input.selectionStart, input.selectionEnd, 'end')
  input.dispatchEvent(new Event('input', { bubbles: true }))
}

/** The line keeps its height while it is measured, because a taller feed would lose its scroll position. */
function fitHeight(input: HTMLTextAreaElement) {
  const line = input.parentElement!
  line.style.height = `${line.offsetHeight}px`
  input.style.overflowY = 'hidden'
  input.style.height = '0'
  const { scrollHeight } = input
  input.style.height = `${Math.min(MAX_HEIGHT, scrollHeight)}px`
  if (scrollHeight > MAX_HEIGHT) input.style.overflowY = 'auto'
  line.style.height = ''
}

export function Composer({ view, ref, onResult, onEmoji }: Props) {
  const store = useStore()
  const { report } = useShell()
  const drafts = useDrafts()
  const entry = useDraft(view)
  const layout = useProjection(({ state }) => layoutOf(state))
  const build = useProjection(({ state }) => state.build)
  const running = useProjection(({ state }) => state.window)
  const bridge = useProjection(({ state }) => state.bridge)
  const session = useProjection(({ state }) => state.session)
  const signedIn = useProjection(({ state }) => state.account.selected !== null)
  const canSignIn = useProjection(({ state }) => state.account.canSignIn)
  const palette = usePalette()
  const input = useRef<HTMLTextAreaElement>(null)
  const emoji = useRef<HTMLButtonElement>(null)
  const [suggestion, setSuggestion] = useState<Suggestion | null>(null)
  const [selected, setSelected] = useState(0)
  const [picker, setPicker] = useState<Anchor | null>(null)

  const text = entry?.text ?? ''
  const home = view.kind === 'whisper' ? 8 : view.id
  const route = entry?.route?.route
  const target = route && 'channel' in route ? route : null
  const channel = target?.channel ?? home
  const redirected = target !== null && text !== '' && channel !== home
  const limit = entry?.route ? entry.route.limit ?? Infinity : limitOf(home)
  const used = entry?.route?.text === text ? entry.route.used : [...text].length
  const attempted = route?.kind === 'unavailable' && /^\/s\s/i.test(text) ? 7 : channel
  const blocked = blockedReason(attempted, { build, window: running, bridge, session })

  // The browser can bring back every text that an element has had. So each conversation, and each text
  // that the player did not type, gets a new element.
  const [writes, rewrite] = useReducer((count: number) => count + 1, 0)
  const filled = useRef<HTMLTextAreaElement>(null)
  const focused = useRef(false)
  const attach = useCallback((element: HTMLTextAreaElement) => {
    input.current = element
    return () => { focused.current = document.activeElement === element }
  }, [])
  useLayoutEffect(() => {
    const element = input.current!
    const isNew = element !== filled.current
    if (isNew) {
      filled.current = element
      element.value = text
      element.setSelectionRange(text.length, text.length)
      if (focused.current) element.focus({ preventScroll: true })
      setSuggestion(null)
    } else if (element.value !== text) {
      rewrite()
      return
    }
    fitHeight(element)
    if (isNew) element.scrollTop = element.scrollHeight
  }, [text, view, writes])

  // A hidden window has no width, and each width wraps the text differently.
  const appearance = useProjection(({ state }) => state.preferences.appearance)
  useEffect(() => {
    const fit = () => fitHeight(input.current!)
    fit()
    addEventListener('resize', fit)
    return () => removeEventListener('resize', fit)
  }, [appearance])

  function refreshSuggestion(element: HTMLTextAreaElement) {
    const caret = element.selectionStart
    const next = caret === element.selectionEnd ? suggest(element.value, caret, store.get()!.rows) : null
    setSuggestion(next)
    setSelected(next?.initial ?? 0)
  }
  function complete(index: number) {
    const element = input.current!
    if (!suggestion) return
    element.setSelectionRange(suggestion.start, suggestion.end)
    replaceSelection(element, `${suggestion.choices[index].value} `)
    setSuggestion(null)
  }
  async function submit() {
    try {
      const result = await drafts.submit(view)
      if (result === 'written' || result === 'queued') emojisIn(text).forEach(onEmoji)
      if (result) onResult(result)
    } catch (fault) {
      report(fault)
    }
  }
  function keyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    // WebKit ends the composition before the key that ended it, and marks that key with 229.
    if (event.nativeEvent.isComposing || event.keyCode === 229) return
    const { key } = event
    if (suggestion) {
      const count = suggestion.choices.length
      const step = { ArrowDown: 1, ArrowUp: -1 }[key]
      if (step) setSelected((selected + step + count) % count)
      else if (key === 'Tab' || (key === 'Enter' && !event.shiftKey)) complete(selected)
      else if (key === 'Escape') setSuggestion(null)
      else return
      event.preventDefault()
      return
    }
    if (key !== 'Enter' || event.shiftKey) return
    event.preventDefault()
    if (!event.repeat) void submit()
  }

  useImperativeHandle(ref, () => ({
    mention(name) {
      const element = input.current!
      replaceSelection(element, mentionInsert(element.value, element.selectionStart, name))
    },
    reply(name) {
      const element = input.current!
      const { selectionStart, selectionEnd, value } = element
      const added = replyText(value, name).length - value.length
      if (added) {
        element.setSelectionRange(0, 0)
        replaceSelection(element, `@${name} `)
      }
      element.focus({ preventScroll: true })
      element.setSelectionRange(selectionStart + added, selectionEnd + added)
    },
  }), [])

  const color = readable(channelColor(channel, layout), palette)
  const level = used >= alarmFrom(limit) ? ' counter-red' : used >= warnFrom(limit) ? ' counter-amber' : ''
  return (
    <div className="composer">
      {suggestion && <SuggestionList {...suggestion} selected={selected} onSelect={setSelected} onChoose={complete} />}
      {redirected && (
        <div className="destination tint" style={tint(color)}>
          {target.kind === 'command' ? 'Command to' : 'To'} {target.peer ? visibleName(target.peer) : NAMES[channel]}
        </div>
      )}
      {blocked && <div className="blocked">{blocked}</div>}
      <div className="composer-line">
        <span className="prompt" aria-hidden="true">&gt;</span>
        <textarea key={`${keyOf(view)} ${writes}`} ref={attach} data-composer="" className={redirected ? 'tint' : undefined} style={tint(color)} rows={1}
          aria-label={`Message to ${view.kind === 'whisper' ? visibleName(view.peer) : NAMES[home]}`} disabled={!signedIn}
          placeholder={signedIn ? 'Type a message...' : canSignIn ? 'Sign in to chat.' : 'No account selected.'} defaultValue=""
          onInput={event => {
            drafts.edit(view, event.currentTarget.value)
            refreshSuggestion(event.currentTarget)
          }}
          onBlur={() => setSuggestion(null)} onKeyDown={keyDown} />
        <button ref={emoji} type="button" className="emoji-button" title="Emoji" aria-label="Emoji" disabled={!signedIn}
          onClick={() => {
            const { right, top } = visualRect(emoji.current!)
            setPicker(picker ? null : { x: right, y: top - 4, alignX: 'end', alignY: 'above' })
          }}>☢</button>
        {limit !== Infinity && (
          <span className={`counter${level}`}>{used}/{limit}{used > limit && ` (${used - limit} over)`}</span>
        )}
      </div>
      {picker && <EmojiPicker at={picker} opener={emoji.current} onClose={() => setPicker(null)} onChoose={value => {
        setPicker(null)
        replaceSelection(input.current!, value)
        onEmoji(value)
      }} />}
    </div>
  )
}
