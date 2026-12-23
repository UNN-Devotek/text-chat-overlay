import { useState } from 'react'
import type { AccountOp, Choice, State } from '../ipc/types'
import { useProjection, useStore } from '../ipc/store'
import { codeMessage, formatFault } from './faults'

const EXPIRY_WARNING_MS = 5 * 60 * 1000

function compareNumericId(a: string, b: string): number {
  try {
    const ba = BigInt(a)
    const bb = BigInt(b)
    return ba < bb ? -1 : ba > bb ? 1 : 0
  } catch {
    return a.localeCompare(b)
  }
}

export function sortChoices(choices: Choice[]): Choice[] {
  return [...choices].sort((a, b) => compareNumericId(a.account.id, b.account.id))
}

function formatExpiry(expiryMs: string | null): string {
  if (!expiryMs) return 'No expiry'
  const ms = Number(expiryMs)
  if (!Number.isFinite(ms)) return 'Unknown expiry'
  return new Date(ms).toLocaleString()
}

export function statusMessage(account: State['account'], session: State['session']): string {
  switch (account.status) {
    case 'none':
      return 'Sign in to chat.'
    case 'signingIn':
      return 'Finish signing in in your browser.'
    case 'unreadable':
      return 'Can’t read the Text Chat file. Check the game folder and permissions, then retry.'
    case 'expired':
      return 'Sign-in expired. Sign in again.'
    case 'invalid':
      return 'Sign-in rejected. Sign in again.'
    case 'signedOut':
      return 'Signed out of the overlay. Sign in to reconnect.'
    case 'ready': {
      const id = account.selected?.id ?? ''
      switch (session.phase) {
        case 'authenticating':
          return `Signing in as ${id}…`
        case 'connected':
          return `Connected as ${id}.`
        case 'connecting':
          return 'Connecting…'
        case 'backoff':
          return 'Reconnecting…'
        case 'reauthenticationRequired':
          return 'Sign-in required.'
        case 'unconfigured':
          return 'Relay is not configured in this build.'
        case 'stopped':
          return 'Disconnected.'
      }
    }
  }
}

function expiringNotice(account: State['account'], session: State['session']): string | null {
  if (session.phase !== 'connected' || !account.selected) return null
  const choice = account.choices.find(
    c => c.account.source === account.selected?.source && c.account.id === account.selected?.id,
  )
  if (!choice?.expiryMs) return null
  const expiry = Number(choice.expiryMs)
  if (!Number.isFinite(expiry)) return null
  const remaining = expiry - Date.now()
  if (remaining > 0 && remaining <= EXPIRY_WARNING_MS) {
    const time = new Date(expiry).toLocaleTimeString()
    return `Your sign-in expires at ${time}. Keep chat connected for automatic renewal.`
  }
  return null
}

function bridgeStatusLabel(bridge: State['bridge']): string {
  switch (bridge.status) {
    case 'live':
      return `Bridge live (${bridge.count} observed)`
    case 'waiting':
      return 'Waiting for server bridge export'
    case 'expired':
      return 'Server bridge export expired'
    case 'conflicting':
      return 'Multiple bridge exports detected — keep only one script extender active'
  }
}

export function FolderControls() {
  const store = useStore()
  const account = useProjection(({ state }) => state.account)
  const bridge = useProjection(({ state }) => state.bridge)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  async function run(op: AccountOp) {
    setBusy(true)
    setError(null)
    try {
      await store.call('account', op)
    } catch (err) {
      setError(formatFault(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="tco-section">
      <h3 className="tco-sec">Game directory</h3>
      <div className="tco-row">
        <div className="tco-note">
          {account.selectedRoot
            ? `Selected folder: ${account.selectedRoot}`
            : 'Choose your Fallout 76 installation.'}
        </div>
        {account.roots.length > 0 && (
          <div className="tco-list" role="radiogroup" aria-label="Detected Fallout 76 installations">
            {account.roots.map((root, index) => {
              const selected = account.selectedRoot === root
              return (
                <div key={root} className={selected ? 'tco-card selected' : 'tco-card'}>
                  <span>{root}</span>
                  <button
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    className={selected ? 'tco-btn tco-btn-sm tco-btn-active' : 'tco-btn tco-btn-sm'}
                    disabled={busy}
                    onClick={() => void run({ kind: 'chooseRoot', index })}
                  >
                    {selected ? 'Selected' : 'Use'}
                  </button>
                </div>
              )
            })}
          </div>
        )}
        <div className="tco-inline-actions">
          <button
            type="button"
            className="tco-btn"
            disabled={busy}
            onClick={() => void run({ kind: 'pickFolder' })}
          >
            Choose game folder
          </button>
          <button
            type="button"
            className="tco-btn"
            disabled={busy}
            onClick={() => void run({ kind: 'discover' })}
          >
            Detect installations
          </button>
        </div>
      </div>
      <div className="tco-note" role="status">
        Bridge status: {bridgeStatusLabel(bridge)}
      </div>
      {error && <div className="tco-inline-err" role="alert">{error}</div>}
    </div>
  )
}

export function AccountSection({ showFolder = true }: { showFolder?: boolean }) {
  const store = useStore()
  const account = useProjection(({ state }) => state.account)
  const session = useProjection(({ state }) => state.session)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  async function run(op: AccountOp) {
    setBusy(true)
    setError(null)
    try {
      await store.call('account', op)
    } catch (err) {
      setError(formatFault(err))
    } finally {
      setBusy(false)
    }
  }

  const orderedChoices = sortChoices(account.choices)
  const expiryWarning = expiringNotice(account, session)
  const canSignOut = account.selected !== null
    || (account.status !== 'none' && account.status !== 'signedOut')

  return (
    <div className="tco-section">
      <h3 className="tco-sec">Account</h3>
      <div className="tco-notice" role="status">
        <p>{statusMessage(account, session)}</p>
        {account.selected && (
          <div className="tco-card-sub">
            Account ID: {account.selected.id} · Source: {account.selected.source === 'service' ? 'Service' : 'Mod'}
          </div>
        )}
      </div>

      {session.problem && (
        <div className="tco-inline-warn" role="alert">
          <p>{codeMessage(session.problem)}</p>
          <div className="tco-inline-actions">
            <button
              type="button"
              className="tco-btn tco-btn-sm"
              disabled={busy}
              onClick={() => void run({ kind: 'retry' })}
            >
              Retry
            </button>
          </div>
        </div>
      )}

      {expiryWarning && (
        <div className="tco-inline-warn" role="status">
          <p>{expiryWarning}</p>
        </div>
      )}

      {account.refreshUnsaved && (
        <div className="tco-inline-warn" role="alert">
          <p>Sign-in renewed for this session only. Check file permissions and retry saving.</p>
          <div className="tco-inline-actions">
            <button
              type="button"
              className="tco-btn tco-btn-sm"
              disabled={busy}
              onClick={() => void run({ kind: 'retrySave' })}
            >
              Retry save
            </button>
          </div>
        </div>
      )}

      <div className="tco-inline-actions tco-row">
        {account.canSignIn && account.status !== 'signingIn' && (
          <button
            type="button"
            className="tco-btn tco-btn-primary"
            disabled={busy}
            onClick={() => void run({ kind: 'signIn' })}
          >
            Sign in
          </button>
        )}
        {account.status === 'signingIn' && (
          <button
            type="button"
            className="tco-btn"
            disabled={busy}
            onClick={() => void run({ kind: 'cancelSignIn' })}
          >
            Cancel
          </button>
        )}
        {account.status === 'unreadable' && (
          <>
            <button
              type="button"
              className="tco-btn"
              disabled={busy}
              onClick={() => void run({ kind: 'retry' })}
            >
              Retry
            </button>
            <button
              type="button"
              className="tco-btn"
              disabled={busy}
              onClick={() => void run({ kind: 'pickFolder' })}
            >
              Choose game folder
            </button>
          </>
        )}
        {canSignOut && (
          <button
            type="button"
            className="tco-btn"
            disabled={busy}
            onClick={() => void run({ kind: 'signOut' })}
          >
            Sign out
          </button>
        )}
      </div>

      {orderedChoices.length > 0 && (
        <>
          <h3 className="tco-sec">Choose account</h3>
          <div className="tco-list" aria-label="Available accounts">
            {orderedChoices.map(choice => {
              const isSelected = account.selected?.source === choice.account.source
                && account.selected?.id === choice.account.id
              return (
                <div
                  key={`${choice.account.source}:${choice.account.id}`}
                  className={isSelected ? 'tco-card selected' : 'tco-card'}
                >
                  <div className="tco-card-meta">
                    <span>
                      ID {choice.account.id} ({choice.account.source === 'service' ? 'Service' : 'Mod'})
                    </span>
                    <span className="tco-card-sub">
                      {choice.available ? 'Available' : 'Unavailable'} · Expires: {formatExpiry(choice.expiryMs)}
                    </span>
                  </div>
                  <button
                    type="button"
                    className={isSelected ? 'tco-btn tco-btn-sm tco-btn-active' : 'tco-btn tco-btn-sm'}
                    disabled={busy || !choice.available}
                    onClick={() => void run({ kind: 'chooseAccount', account: choice.account })}
                  >
                    {isSelected ? 'Active' : 'Switch account'}
                  </button>
                </div>
              )
            })}
          </div>
        </>
      )}

      {error && <div className="tco-inline-err" role="alert">{error}</div>}
      {showFolder && <FolderControls />}
    </div>
  )
}
