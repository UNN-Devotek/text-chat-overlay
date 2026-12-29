import { useEffect, useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { BridgeMode, BridgeModeOp, State } from '../ipc/types'
import { needsRegistration } from '../shell/messages'
import { formatFault, type OnError } from './faults'

const TEXT: Record<BridgeMode, string> = {
  needsMod: 'Local, Party and Server need the bridge mode of the Text Chat mod. It needs Text Chat 7.0 or later. '
    + 'Install it and start the game once, then check again.',
  off: 'In bridge mode the Text Chat mod tells the overlay your name and the players around you. Local, Party and '
    + 'Server need it. While it is on, the in-game chat window is disabled and you chat in the overlay.',
  on: 'Bridge mode is on. The in-game chat window of the Text Chat mod is disabled and you chat in the overlay. '
    + 'Turn bridge mode off to get the window back.',
}

function statusText({ status, count }: State['bridge']): string {
  switch (status) {
    case 'live':
      return `Receiving data. Players on the server, including you: ${count}.`
    case 'waiting':
      return 'No data yet. Enter a world.'
    case 'expired':
      return 'No recent data from the Text Chat mod.'
  }
}

export function BridgeModeSection({ onError }: { onError: OnError }) {
  const store = useStore()
  const root = useProjection(({ state }) => state.account.selectedRoot)
  const mustRegister = useProjection(({ state }) => needsRegistration(state.account))
  const isGameRunning = useProjection(({ state }) => state.window.running)
  const bridge = useProjection(({ state }) => state.bridge)
  const [found, setFound] = useState<{ root: string | null, mode: BridgeMode } | null>(null)
  const [busy, setBusy] = useState(false)

  async function run(kind: BridgeModeOp['kind']) {
    setBusy(true)
    onError(null)
    try {
      setFound({ root, mode: await store.call('bridge_mode', { kind }) })
    } catch (err) {
      onError(formatFault(err))
    } finally {
      setBusy(false)
    }
  }

  useEffect(() => {
    if (root) void run('check')
  }, [root, isGameRunning])

  const mode = found && found.root === root ? found.mode : null
  if (!mode || (mustRegister && mode !== 'on')) return null

  const change = (kind: BridgeModeOp['kind'], label: string, isPrimary = false) => (
    <button
      type="button"
      className={isPrimary ? 'tco-btn tco-btn-primary' : 'tco-btn'}
      disabled={busy || isGameRunning}
      onClick={() => void run(kind)}
    >
      {label}
    </button>
  )
  return (
    <div className="tco-section">
      <h3 className="tco-sec">Bridge mode</h3>
      <p className="tco-note" role="status">
        {mustRegister
          ? 'Bridge mode is on. The Text Chat mod can link your account only while it is off.'
          : TEXT[mode]}
      </p>
      {mode === 'on' && !mustRegister && <p className="tco-note" role="status">{statusText(bridge)}</p>}
      <div className="tco-inline-actions">
        {mode === 'needsMod' && (
          <>
            <button
              type="button"
              className="tco-btn"
              onClick={() => {
                store.call('open_link', { kind: 'app', target: { kind: 'textchat' } })
                  .catch(err => onError(formatFault(err)))
              }}
            >
              Get the Text Chat mod
            </button>
            <button type="button" className="tco-btn" disabled={busy} onClick={() => void run('check')}>
              Check again
            </button>
          </>
        )}
        {mode === 'off' && change('turnOn', 'Turn on bridge mode', true)}
        {mode === 'on' && change('turnOff', 'Turn off bridge mode', mustRegister)}
        {mode !== 'needsMod' && isGameRunning && <span className="tco-note">Close Fallout 76 to change this.</span>}
      </div>
    </div>
  )
}
