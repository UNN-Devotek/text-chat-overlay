import { useRef, useState } from 'react'
import { SERVER } from '../chat/channels'
import { useProjection, useStore } from '../ipc/store'
import type { SurfaceOp } from '../ipc/types'
import { visualRect } from './geometry'
import { shortKey } from './Hints'
import { sessionText } from './messages'
import { Menu, Popup, type Anchor } from './Popup'
import { useShell } from './surface'
import { useModeratorItems } from '../chat/moderation'
import { TextMenu, selectedText, textAt } from './TextMenu'

/** Time to cross the space between the button and its popup. */
const LEAVE_MS = 250

function below(element: Element): Anchor {
  const { right, bottom } = visualRect(element)
  return { x: right, y: bottom + 4, alignX: 'end', alignY: 'below' }
}

function Status() {
  const session = useProjection(({ state }) => state.session)
  const update = useProjection(({ state }) => state.build.update)
  const account = useProjection(({ state }) => state.account)
  const { names, count } = useProjection(({ state }) => state.bridge)
  const inWorld = useProjection(({ state }) => state.bridge.status === 'live' && state.chat.revealed.includes(SERVER))
  const pinned = useProjection(({ state }) => state.preferences.layout?.alwaysShowServerStats)
  const button = useRef<HTMLButtonElement>(null)
  const [at, setAt] = useState<Anchor | null>(null)
  const [menu, setMenu] = useState<ReturnType<typeof textAt>>(null)
  const moderatorItems = useModeratorItems(menu?.name ?? null)
  const list = useRef<HTMLDivElement>(null)
  const inside = useRef(false)
  const leaving = useRef(0)
  const open = () => setAt(below(button.current!))
  const close = () => {
    setAt(null)
    setMenu(null)
  }
  const enter = () => {
    inside.current = true
    clearTimeout(leaving.current)
    open()
  }
  const leave = () => {
    inside.current = false
    // The player can still copy the selection.
    if (selectedText() && list.current?.contains(getSelection()!.anchorNode)) return
    leaving.current = window.setTimeout(close, LEAVE_MS)
  }
  // A press in the popup takes the focus from the button.
  const blur = () => { if (!inside.current) close() }
  const connected = session.phase === 'connected'
  const observed = `${count} observed on Server`
  // The popup is a child here too, so its pointer events count as inside.
  return <span className="status" onPointerEnter={enter} onPointerLeave={leave}>
    <button ref={button} type="button" className={`header-button status-dot${connected ? ' live' : ''}${update ? ' update' : ''}`}
      aria-label={`Connection status: ${connected ? 'live' : 'offline'}${update ? ', update available' : ''}`} aria-expanded={at !== null}
      onFocus={open} onBlur={blur} onClick={open}>
      <svg aria-hidden="true" width="8" height="8" viewBox="0 0 8 8" fill="currentColor"><circle cx="4" cy="4" r="4" /></svg>
    </button>
    {pinned && inWorld && <span className="server-count" title={observed}>{count} Server</span>}
    {at && (
      <Popup at={at} layer="popup" role="tooltip" label="Connection status" className="status-popup"
        opener={button.current} onClose={close}>
        <div ref={list} onContextMenu={event => {
          event.preventDefault()
          setMenu(textAt(event))
        }}>
          <div>{sessionText({ session, account })}</div>
          {update && <div>Update available: v{update}</div>}
          {inWorld && <div>{observed}</div>}
          {inWorld && names.length > 0 && <ul className="server-names">{names.map(name => <li key={name}>{name}</li>)}</ul>}
        </div>
      </Popup>
    )}
    {menu && <TextMenu target={menu} items={moderatorItems} onClose={() => setMenu(null)} />}
  </span>
}

export function HeaderControls() {
  const store = useStore()
  const { report } = useShell()
  const queued = useProjection(({ state }) => state.chat.queued)
  const update = useProjection(({ state }) => state.build.update)
  const clickThrough = useProjection(({ state }) => state.window.pointer === 'manual')
  const key = useProjection(({ state }) => shortKey(state.preferences.keys, 'clickThrough'))
  const arrow = useRef<HTMLButtonElement>(null)
  const [at, setAt] = useState<Anchor | null>(null)
  const surface = (kind: 'hide' | 'minimize' | 'quit') => () => store.call('surface', { kind } satisfies SurfaceOp).catch(report)
  return (
    <div className="header-controls" data-no-drag="">
      {queued > 0 && <span className="queued">{queued} queued</span>}
      {clickThrough && <span className="click-through">Click-through{key && <span className="click-through-key"> ({key})</span>}</span>}
      <Status />
      <button ref={arrow} type="button" className="header-button header-icon" title="Overlay actions"
        aria-label="Overlay actions" aria-haspopup="menu" aria-expanded={at !== null}
        onClick={() => setAt(at ? null : below(arrow.current!))}>
        <svg aria-hidden="true" width="12" height="12" viewBox="-8 -8 16 16" fill="none" stroke="currentColor"
          strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round">
          <polyline points={at ? '-4.5,2.25 0,-2.25 4.5,2.25' : '-4.5,-2.25 0,2.25 4.5,-2.25'} />
        </svg>
      </button>
      <button type="button" className="header-button header-icon header-close" title="Close" aria-label="Close"
        onClick={surface('hide')}>✕</button>
      {at && <Menu at={at} label="Overlay actions" opener={arrow.current} onClose={() => setAt(null)} items={[
        ...(update ? [{
          label: `Download v${update}`,
          run: () => void store.call('open_link', { kind: 'app', target: { kind: 'updates' } }).catch(report),
        }] : []),
        { label: 'Refresh', run: () => void store.call('account', { kind: 'retry' }).catch(report) },
        { label: 'Settings', run: () => void store.call('panel', { kind: 'openSettings' }).catch(report) },
        { label: 'Minimize', run: () => void surface('minimize')() },
        { label: 'Quit', run: () => void surface('quit')() },
      ]} />}
    </div>
  )
}
