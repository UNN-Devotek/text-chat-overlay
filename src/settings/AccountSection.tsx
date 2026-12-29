import { useId, useState } from 'react'
import type { AccountOp, State } from '../ipc/types'
import { useProjection, useStore } from '../ipc/store'
import { useExpiryWarning } from '../shell/expiry'
import { accountText, codeMessage } from '../shell/messages'
import { formatFault, isFault, type OnError } from './faults'
import { RegisterSteps } from './RegisterSteps'

function statusMessage(account: State['account'], session: State['session']): string {
  const text = accountText(account)
  if (text) return text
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
      return 'Dev backend not configured.'
    case 'stopped':
      return 'Disconnected.'
  }
}

function bridgeStatusLabel(bridge: State['bridge']): string {
  switch (bridge.status) {
    case 'live':
      return `Bridge live (${bridge.count} observed)`
    case 'waiting':
      return 'Waiting for the server bridge'
    case 'expired':
      return 'No recent data from the server bridge'
  }
}

function useAccountOp(onError: OnError) {
  const store = useStore()
  const [busy, setBusy] = useState(false)

  async function run(op: AccountOp) {
    setBusy(true)
    onError(null)
    try {
      await store.call('account', op)
    } catch (err) {
      onError(op.kind === 'pickFolder' && isFault(err) && err.code === 'invalid'
        ? 'Choose the folder that contains Fallout76.exe or Project76_GamePass.exe.'
        : formatFault(err))
    } finally {
      setBusy(false)
    }
  }
  return { busy, run }
}

export function FolderControls({ onError }: { onError: OnError }) {
  const account = useProjection(({ state }) => state.account)
  const bridge = useProjection(({ state }) => state.bridge)
  const { busy, run } = useAccountOp(onError)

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
    </div>
  )
}

function NameEntry({ saved, busy, onSave }: { saved: string, busy: boolean, onSave: (name: string) => void }) {
  const inputId = useId()
  const [draft, setDraft] = useState(saved)
  const name = draft.trim()
  return (
    <form
      className="tco-row"
      onSubmit={event => {
        event.preventDefault()
        onSave(name)
      }}
    >
      <label className="tco-lbl" htmlFor={inputId}>In-game name</label>
      <div className="tco-line">
        <input
          id={inputId}
          type="text"
          className="tco-input"
          maxLength={64}
          value={draft}
          onChange={event => setDraft(event.target.value)}
        />
        <button type="submit" className="tco-btn" disabled={busy || !name || name === saved}>
          Save name
        </button>
      </div>
      <p className="tco-note">
        Use the exact name of the Fallout 76 account that signed in with the Text Chat mod. With the
        server bridge mod, enter a world once and the overlay takes the name from the game.
      </p>
    </form>
  )
}

export function AccountSection({ showFolder, onError }: { showFolder: boolean, onError: OnError }) {
  const account = useProjection(({ state }) => state.account)
  const session = useProjection(({ state }) => state.session)
  const { busy, run } = useAccountOp(onError)
  const store = useStore()

  const openPage = (kind: 'textchat' | 'register') => {
    store.call('open_link', { kind: 'app', target: { kind } }).catch(err => onError(formatFault(err)))
  }
  const canRetry = ['unreadable', 'expired', 'invalid', 'unregistered'].includes(account.status)
  const mustRegister = !account.canSignIn
    && ['none', 'expired', 'invalid', 'unregistered'].includes(account.status)
  const expiryWarning = useExpiryWarning()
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

      {account.nameEntry !== null && (
        <NameEntry
          key={`${account.selected?.id}:${account.nameEntry}`}
          saved={account.nameEntry}
          busy={busy}
          onSave={name => void run({ kind: 'setName', name })}
        />
      )}

      {account.signInFailed && (
        <div className="tco-inline-err" role="alert">{codeMessage('signInFailed')}</div>
      )}

      {mustRegister && <RegisterSteps canRetry={canRetry} onRegister={() => openPage('register')} />}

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
        {mustRegister && (
          <button
            type="button"
            className="tco-btn"
            onClick={() => openPage('textchat')}
          >
            Get the Text Chat mod
          </button>
        )}
        {!account.canSignIn && account.status === 'signedOut' && (
          <button
            type="button"
            className="tco-btn tco-btn-primary"
            disabled={busy}
            onClick={() => void run({ kind: 'retry' })}
          >
            Sign in again
          </button>
        )}
        {canRetry && (
          <button
            type="button"
            className="tco-btn"
            disabled={busy}
            onClick={() => void run({ kind: 'retry' })}
          >
            Retry
          </button>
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

      {showFolder && <FolderControls onError={onError} />}
    </div>
  )
}
