import { useEffect, useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { BridgeMode, BridgeModeOp, State } from '../ipc/types'
import { needsRegistration } from '../shell/messages'
import { Toggle } from './controls'
import { formatFault, type OnError } from './faults'

const CHECK_MS = 2000

const TEXT: Record<BridgeMode, string> = {
  needsMod: 'Local, Party and Server need the bridge mode of the Text Chat mod. It needs Text Chat 7.0 or later. '
    + 'Install it and start the game once. The overlay then finds it by itself.',
  off: 'In bridge mode the Text Chat mod tells the overlay your name and the players around you. Local, Party and '
    + 'Server need it. After you link your account, fully close and reopen Fallout 76 to hide the in-game chat.',
  on: 'Bridge mode is on. Once your account is linked, the in-game chat hides the next time Fallout 76 starts. '
    + 'Turn bridge mode off to get the in-game chat back.',
}

function statusText({ status, count }: State['bridge']): string {
  switch (status) {
    case 'live':
      return `Receiving data. Players on the server, including you: ${count}.`
    case 'waiting':
      return 'No data yet. Enter a world. If you already are in one, restart the game.'
    case 'expired':
      return 'No recent data from the Text Chat mod. If you are in a world, restart the game.'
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
  useEffect(() => {
    if (mode !== 'needsMod') return
    const timer = setInterval(() => {
      store.call('bridge_mode', { kind: 'check' }).then(next => {
        if (next !== 'needsMod') setFound({ root, mode: next })
      }, () => {})
    }, CHECK_MS)
    return () => clearInterval(timer)
  }, [mode, root, store])
  if (!mode || (mustRegister && mode !== 'on')) return null

  return (
    <div className="tco-section">
      <h3 className="tco-sec">Bridge mode</h3>
      {mode !== 'needsMod' && (
        <Toggle label="Use bridge mode" checked={mode === 'on'} disabled={busy}
          onChange={value => void run(value ? 'turnOn' : 'turnOff')} />
      )}
      {mode !== 'needsMod' && isGameRunning && (
        <p className="tco-note">Fallout 76 is running. Fully close and reopen the game to apply changes.</p>
      )}
      <p className="tco-note" role="status">
        {TEXT[mode]}
      </p>
      {mode === 'on' && <p className="tco-note">
        The Text Chat mod handles its own sign-in when it reconnects. To link your account, enter a world and
        look for the verification code in the overlay or the in-game chat. With older versions that hide the
        in-game chat during registration, turn bridge mode off if no code appears.
      </p>}
      {mode === 'on' && !mustRegister && <p className="tco-note" role="status">{statusText(bridge)}</p>}
      {mode === 'needsMod' && (
        <div className="tco-inline-actions">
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
        </div>
      )}
    </div>
  )
}
