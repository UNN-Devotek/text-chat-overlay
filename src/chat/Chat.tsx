import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { Id, Submission, View } from '../ipc/types'
import { HeaderControls } from '../shell/HeaderControls'
import { focusComposer } from '../shell/useComposerFocus'
import { useShell } from '../shell/surface'
import { jumpTarget, mentionCounts } from './attention'
import { channelView, layoutOf, mainTab, rowsOf, visibleTabs } from './channels'
import './chat.css'
import './composer.css'
import { Composer, type ComposerHandle } from './Composer'
import { DraftsContext, createDrafts } from './drafts'
import { Feed } from './Feed'
import type { RowActions } from './FeedRow'
import { Inbox } from './Inbox'
import { LocalHelp } from './LocalHelp'
import { MainTabs } from './MainTabs'
import { MessageMenu, type MenuTarget } from './MessageMenu'
import { playPings } from './sound'
import { SubTabs } from './SubTabs'
import { useNavigation, useView, type Navigate } from './useNavigation'

/** Offers mentions of other channels only. */
function JumpToMention({ view, navigate }: { view: View, navigate: Navigate }) {
  const { mentions, revealed } = useProjection(({ state }) => state.chat)
  const rows = useProjection(projection => projection.rows)
  const layout = useProjection(({ state }) => layoutOf(state))
  const target = useMemo(() => {
    if (!mentions.length) return null
    const shown = new Set(rowsOf(rows, view, layout, revealed).map(({ key }) => key))
    const elsewhere = mentions.filter(key => !shown.has(key))
    const visible = rows.filter(({ channel }) => !layout.hidden.includes(channel))
    return jumpTarget(mentionCounts(visible, elsewhere), visibleTabs(layout, revealed))
  }, [mentions, revealed, rows, view, layout])
  if (!target) return null
  return <button type="button" className="jump button" onClick={() => navigate.jump(target)}>Jump to mention</button>
}

export function Chat({ notice, hints }: { notice: ReactNode, hints: ReactNode }) {
  const store = useStore()
  const { report } = useShell()
  const [drafts] = useState(() => createDrafts(store))
  const view = useView()
  const generation = useProjection(projection => projection.generation)
  const navigate = useNavigation()
  const composer = useRef<ComposerHandle>(null)
  const [menu, setMenu] = useState<MenuTarget | null>(null)
  const [help, setHelp] = useState<'help' | 'keybinds' | null>(null)
  const readOnly = view.kind === 'combined'
  const [center, setCenter] = useState<Id | null>(null)

  useEffect(() => drafts.observe(), [drafts])
  useEffect(() => playPings(store), [store])
  useEffect(() => store.onAction(action => { if (action.kind === 'center') setCenter(action.key) }), [store])

  const actions = useMemo<RowActions>(() => ({
    openChannel: id => navigate.select(id === 8 ? { kind: 'inbox' } : channelView(id)),
    mention: readOnly ? null : name => composer.current?.mention(name),
    openLink: (key, span) => void store.call('open_link', { kind: 'chat', key, span }).catch(report),
    menu: (row, x, y) => setMenu({ row, x, y }),
  }), [navigate, store, report, readOnly])

  const whisper = (peer: string) => {
    navigate.select({ kind: 'whisper', peer })
    requestAnimationFrame(focusComposer)
  }
  const showResult = (result: Submission) => {
    if (result === 'help' || result === 'keybinds') setHelp(result)
  }
  return (
    <DraftsContext value={drafts}>
      <MainTabs view={view} navigate={navigate} controls={<HeaderControls />} />
      {mainTab(view) !== 'pm' && <SubTabs view={view} navigate={navigate} />}
      <div className="collapsible chat">
        {view.kind === 'inbox' ? <Inbox navigate={navigate} /> : <>
          {view.kind === 'whisper' && (
            <header className="conversation">
              <button type="button" onClick={() => navigate.select({ kind: 'inbox' })}>&lt; BACK TO INBOX</button>
              <b>{view.peer}</b>
            </header>
          )}
          <Feed key={`${generation} ${JSON.stringify(view)}`} view={view} actions={actions} center={center} onCentered={() => setCenter(null)} />
        </>}
        <div className="lower">
          <JumpToMention view={view} navigate={navigate} />
          {notice}
          {(view.kind === 'channel' || view.kind === 'whisper') && (
            <Composer ref={composer} view={view} onResult={showResult} onEmoji={navigate.recent} />
          )}
          {readOnly && <p className="read-only">Combined feed. Choose a channel to send.</p>}
        </div>
        {hints}
      </div>
      {menu && (
        <MessageMenu target={menu} onClose={() => setMenu(null)} onWhisper={whisper} onIgnore={navigate.ignore}
          onReply={readOnly ? null : name => composer.current?.reply(name)} />
      )}
      {help && <LocalHelp topic={help} onClose={() => setHelp(null)} />}
    </DraftsContext>
  )
}
