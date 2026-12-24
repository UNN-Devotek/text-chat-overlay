import { useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import { AccountSection } from './AccountSection'
import { AppearanceTab } from './AppearanceTab'
import { BridgeModSection } from './BridgeModSection'
import { Dialog } from './Dialog'
import { useEdits } from './edits'
import { KeybindsTab } from './KeybindsTab'
import { codeMessage } from '../shell/messages'
import { formatFault } from './faults'

type TabId = 'identity' | 'keybinds' | 'appearance'

const TABS: readonly { id: TabId, label: string }[] = [
  { id: 'identity', label: 'Identity' },
  { id: 'keybinds', label: 'Keybinds' },
  { id: 'appearance', label: 'Appearance' },
]

let lastTab: TabId = 'identity'

export function SettingsPanel() {
  const store = useStore()
  const version = useProjection(({ state }) => state.build.version)
  const problem = useProjection(({ state }) => state.preferences.problem)
  const [tab, setTab] = useState(lastTab)
  const [confirmReset, setConfirmReset] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const edits = useEdits(setError)

  const selectTab = (id: TabId) => {
    setError(null)
    setTab(lastTab = id)
  }

  async function close() {
    setError(null)
    try {
      if (!await edits.flush()) return
      await store.call('panel', { kind: 'close' })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  async function resetDefaults() {
    setError(null)
    setConfirmReset(false)
    try {
      await store.call('preferences', { kind: 'resetDefaults' })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  async function retrySave() {
    setError(null)
    try {
      await store.call('preferences', { kind: 'retrySave' })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  return (
    <Dialog title="Settings" detail={`v${version}`} closeLabel="Close settings" showsChat onClose={() => void close()}>
      <div className="tco-nav" role="tablist" aria-label="Settings sections">
        {TABS.map((item, index) => (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={tab === item.id}
            tabIndex={tab === item.id ? 0 : -1}
            className={tab === item.id ? 'tco-navbtn active' : 'tco-navbtn'}
            onClick={() => selectTab(item.id)}
            onKeyDown={e => {
              if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
                e.preventDefault()
                const next = (index + (e.key === 'ArrowRight' ? 1 : -1) + TABS.length) % TABS.length
                selectTab(TABS[next].id)
                ;(e.currentTarget.parentElement!.children[next] as HTMLElement).focus()
              }
            }}
          >
            {item.label}
          </button>
        ))}
      </div>

      <div key={tab} className="tco-body" role="tabpanel">
        {problem && (
          <div className="tco-inline-warn" role="alert">
            <p>
              {problem === 'warning'
                ? 'Some saved settings were invalid. Their defaults are in use.'
                : codeMessage(problem)}
            </p>
            {(problem === 'storage' || problem === 'readOnly') && (
              <div className="tco-inline-actions">
                <button type="button" className="tco-btn tco-btn-sm" onClick={() => void retrySave()}>
                  Retry save
                </button>
              </div>
            )}
          </div>
        )}

        {tab === 'identity' && (
          <>
            <AccountSection showFolder onError={setError} />
            <BridgeModSection onError={setError} />
          </>
        )}
        {tab === 'keybinds' && <KeybindsTab edits={edits} onError={setError} />}
        {tab === 'appearance' && <AppearanceTab edits={edits} onError={setError} />}
        <p className="tco-disclaimer">
          Unofficial fan project — not affiliated with, endorsed, or sponsored by Bethesda Softworks or ZeniMax Media. Fallout® is a trademark of ZeniMax Media, Inc.
        </p>
      </div>

      {error && <div className="tco-inline-err" role="alert">{error}</div>}

      {confirmReset && (
        <div className="tco-inline-warn" role="alert">
          <p>
            Reset appearance, idle behavior, notifications, shortcuts and presets to defaults? Account setup and channel layout are kept.
          </p>
          <div className="tco-inline-actions">
            <button type="button" className="tco-btn tco-btn-primary" onClick={() => void resetDefaults()}>
              Confirm reset
            </button>
            <button type="button" className="tco-btn" onClick={() => setConfirmReset(false)}>
              Cancel
            </button>
          </div>
        </div>
      )}

      <div className="tco-footer">
        <button
          type="button"
          className="tco-btn"
          onClick={() => {
            setError(null)
            setConfirmReset(v => !v)
          }}
        >
          RESET DEFAULTS
        </button>
        <span className="tco-spacer" />
        <button type="button" className="tco-btn tco-btn-primary" onClick={() => void close()}>
          CLOSE
        </button>
      </div>
    </Dialog>
  )
}
