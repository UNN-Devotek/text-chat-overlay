import { useRef, useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { SurfaceOp } from '../ipc/types'
import { visualRect } from './geometry'
import { sessionText } from './messages'
import { ModeratorTag } from './ModeratorTag'
import { Menu, Popup, type Anchor } from './Popup'
import { useShell } from './surface'

function below(element: Element): Anchor {
  const { right, bottom } = visualRect(element)
  return { x: right, y: bottom + 4, alignX: 'end', alignY: 'below' }
}

function Status() {
  const session = useProjection(({ state }) => state.session)
  const account = useProjection(({ state }) => state.account)
  const { status, names, count } = useProjection(({ state }) => state.bridge)
  const pinned = useProjection(({ state }) => state.preferences.layout?.alwaysShowServerStats)
  const button = useRef<HTMLButtonElement>(null)
  const [at, setAt] = useState<Anchor | null>(null)
  const open = () => setAt(below(button.current!))
  const close = () => setAt(null)
  const live = status === 'live'
  const connected = session.phase === 'connected'
  const observed = live ? `${count} observed on Server` : 'Server players: unavailable'
  return <>
    <button ref={button} type="button" className={`header-button${connected ? '' : ' offline'}`}
      aria-label="Connection status" aria-expanded={at !== null}
      onPointerEnter={open} onPointerLeave={close} onFocus={open} onBlur={close} onClick={open}>
      ●<span className="status-text"> {connected ? 'Live' : 'Offline'}</span>
    </button>
    {pinned && live && <span className="server-count" title={observed}>{count} Server</span>}
    {at && (
      <Popup at={at} layer="popup" role="tooltip" label="Connection status" className="status-popup"
        opener={button.current} onClose={close}>
        <div>{sessionText({ session, account })}<ModeratorTag /></div>
        <div>{observed}</div>
        {live && names.length > 0 && <ul className="server-names">{names.map(name => <li key={name}>{name}</li>)}</ul>}
      </Popup>
    )}
  </>
}

export function HeaderControls() {
  const store = useStore()
  const { report } = useShell()
  const connected = useProjection(({ state }) => state.session.phase === 'connected')
  const queued = useProjection(({ state }) => state.chat.queued)
  const tray = useProjection(({ state }) => state.window.tray)
  const arrow = useRef<HTMLButtonElement>(null)
  const [at, setAt] = useState<Anchor | null>(null)
  const surface = (kind: 'hide' | 'minimize' | 'quit') => () => store.call('surface', { kind } satisfies SurfaceOp).catch(report)
  return (
    <div className="header-controls" data-no-drag="">
      {queued > 0 && <span className="queued">{queued} queued</span>}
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
        ...(connected ? [] : [{ label: 'Refresh', run: () => void store.call('account', { kind: 'retry' }).catch(report) }]),
        { label: 'Settings', run: () => void store.call('panel', { kind: 'openSettings' }).catch(report) },
        { label: 'Minimize', run: () => void surface('minimize')() },
        ...(tray ? [] : [{ label: 'Quit', run: () => void surface('quit')() }]),
      ]} />}
    </div>
  )
}
