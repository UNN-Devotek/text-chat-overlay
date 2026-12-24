import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { Id, Submission } from '../ipc/types'
import { HeaderControls } from '../shell/HeaderControls'
import { focusComposer } from '../shell/useComposerFocus'
import { useShell } from '../shell/surface'
import { ChannelRow } from './ChannelRow'
import { channelView } from './channels'
import './chat.css'
import './composer.css'
import { Composer, type ComposerHandle } from './Composer'
import { DraftsContext, createDrafts } from './drafts'
import { Feed } from './Feed'
import type { RowActions } from './FeedRow'
import { Inbox } from './Inbox'
import { LocalHelp } from './LocalHelp'
import { MessageMenu, type MenuTarget } from './MessageMenu'
import { playPings } from './sound'
import { useNavigation, useView, type Navigate } from './useNavigation'
import { visibleName } from './whispers'

function JumpToMention({ navigate }: { navigate: Navigate }) {
  const target = useProjection(({ state }) => state.chat.jump)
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
  const [center, setCenter] = useState<Id | null>(null)

  useEffect(() => drafts.observe(), [drafts])
  useEffect(() => playPings(store), [store])
  useEffect(() => store.onAction(action => { if (action.kind === 'center') setCenter(action.key) }), [store])

  const actions = useMemo<RowActions>(() => ({
    openChannel: id => navigate.select(channelView(id)),
    mention: name => composer.current?.mention(name),
    openLink: (key, span) => void store.call('open_link', { kind: 'chat', key, span }).catch(report),
    menu: (row, x, y) => setMenu({ row, x, y }),
  }), [navigate, store, report])

  const opening = useRef(false)
  const whisper = (peer: string) => {
    opening.current = true
    navigate.select({ kind: 'whisper', peer })
    requestAnimationFrame(focusComposer)
  }
  useEffect(() => {
    if (opening.current && view.kind === 'whisper') focusComposer()
    opening.current = false
  }, [view])
  const showResult = (result: Submission) => {
    if (result === 'help' || result === 'keybinds') setHelp(result)
  }
  const closeHelp = () => {
    setHelp(null)
    requestAnimationFrame(() => { if (document.activeElement === document.body) focusComposer() })
  }
  return (
    <DraftsContext value={drafts}>
      <ChannelRow view={view} navigate={navigate} controls={<HeaderControls />} />
      <div className="collapsible chat">
        {view.kind === 'inbox' ? <Inbox onOpen={whisper} /> : <>
          {view.kind === 'whisper' && (
            <header className="conversation">
              <button type="button" onClick={() => navigate.select({ kind: 'inbox' })}>&lt; BACK TO INBOX</button>
              <b>{visibleName(view.peer)}</b>
            </header>
          )}
          <Feed key={`${generation} ${JSON.stringify(view)}`} view={view} actions={actions} center={center} onCentered={() => setCenter(null)} />
        </>}
        <div className="lower">
          <JumpToMention navigate={navigate} />
          {notice}
          {view.kind !== 'inbox' && (
            <Composer key={generation} ref={composer} view={view} onResult={showResult} onEmoji={navigate.recent} />
          )}
        </div>
        {hints}
      </div>
      {menu && (
        <MessageMenu target={menu} onClose={() => setMenu(null)} onWhisper={whisper} onIgnore={navigate.ignore}
          onReply={name => composer.current?.reply(name)} />
      )}
      {help && <LocalHelp topic={help} onClose={closeHelp} />}
    </DraftsContext>
  )
}
