import { useEffect, useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { BridgeMod, BridgeModOp } from '../ipc/types'
import { formatFault, type OnError } from './faults'

const TEXT: Record<Exclude<BridgeMod, 'unavailable'>, string> = {
  needsLoader: 'The optional server bridge mod needs HUDModLoader 72 or later. Install HUDModLoader, then check again.',
  absent: 'Optional. The mod gives the overlay your in-game name and the names of the players around you. It also needs '
    + 'one script extender, xScal 0.2.17 or later or the latest ZFE. The overlay adds one file to the Data folder of '
    + 'the game and one entry to each of its two mod lists.',
  outdated: 'The server bridge mod in the game is incomplete or belongs to another version of the overlay.',
  installed: 'The server bridge mod is installed. It starts when you enter a world.',
}

export function BridgeModSection({ onError }: { onError: OnError }) {
  const store = useStore()
  const root = useProjection(({ state }) => state.account.selectedRoot)
  const [found, setFound] = useState<{ root: string | null, status: BridgeMod } | null>(null)
  const [busy, setBusy] = useState(false)

  async function run(kind: BridgeModOp['kind']) {
    setBusy(true)
    onError(null)
    try {
      setFound({ root, status: await store.call('bridge_mod', { kind }) })
    } catch (err) {
      onError(formatFault(err))
    } finally {
      setBusy(false)
    }
  }

  useEffect(() => {
    if (root) void run('check')
  }, [root])

  const status = found && found.root === root ? found.status : null
  if (!status || status === 'unavailable') return null

  const action = (kind: BridgeModOp['kind'], label: string) => (
    <button type="button" className="tco-btn" disabled={busy} onClick={() => void run(kind)}>{label}</button>
  )
  return (
    <div className="tco-section">
      <h3 className="tco-sec">Server bridge mod</h3>
      <p className="tco-note" role="status">{TEXT[status]}</p>
      <div className="tco-inline-actions">
        {status === 'needsLoader' && (
          <>
            <button
              type="button"
              className="tco-btn"
              onClick={() => {
                store.call('open_link', { kind: 'app', target: { kind: 'hudmodloader' } })
                  .catch(err => onError(formatFault(err)))
              }}
            >
              Get HUDModLoader
            </button>
            {action('check', 'Check again')}
          </>
        )}
        {status === 'absent' && action('install', 'Install server bridge mod')}
        {status === 'outdated' && action('install', 'Update')}
        {(status === 'outdated' || status === 'installed') && action('remove', 'Remove')}
      </div>
    </div>
  )
}
