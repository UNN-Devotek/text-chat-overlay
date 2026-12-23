import { useCallback, useEffect, useRef, useState } from 'react'
import { useProjection, useStore } from '../ipc/store'
import { AccountSection } from './AccountSection'
import { AppearanceTab } from './AppearanceTab'
import { KeybindsTab } from './KeybindsTab'
import { codeMessage, formatFault } from './faults'

type TabId = 'identity' | 'keybinds' | 'appearance'

const TABS: readonly { id: TabId, label: string }[] = [
  { id: 'identity', label: 'Identity' },
  { id: 'keybinds', label: 'Keybinds' },
  { id: 'appearance', label: 'Appearance' },
]

export function SettingsPanel() {
  const store = useStore()
  const version = useProjection(({ state }) => state.build.version)
  const problem = useProjection(({ state }) => state.preferences.problem)
  const [tab, setTab] = useState<TabId>('identity')
  const [confirmReset, setConfirmReset] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const flushRef = useRef<(() => Promise<void>) | null>(null)

  const registerFlush = useCallback((fn: (() => Promise<void>) | null) => {
    flushRef.current = fn
  }, [])

  const close = useCallback(async () => {
    setError(null)
    try {
      await flushRef.current?.()
      await store.call('panel', { kind: 'close' })
    } catch (err) {
      setError(formatFault(err))
    }
  }, [store])

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !e.defaultPrevented) {
        e.preventDefault()
        void close()
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [close])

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
    <div
      className="tco-backdrop"
      onMouseDown={e => {
        if (e.target === e.currentTarget) void close()
      }}
    >
      <div className="tco-panel" role="dialog" aria-modal="true" aria-labelledby="tco-settings-title">
        <div className="tco-head">
          <h2 id="tco-settings-title" className="tco-title">Settings</h2>
          <span className="tco-ver">v{version}</span>
          <button
            type="button"
            className="tco-head-close"
            aria-label="Close settings"
            onClick={() => void close()}
          >
            ×
          </button>
        </div>

        <div className="tco-disclaimer">
          Unofficial fan project — not affiliated with, endorsed, or sponsored by Bethesda Softworks or ZeniMax Media. Fallout® is a trademark of ZeniMax Media, Inc.
        </div>

        <div className="tco-nav" role="tablist" aria-label="Settings sections">
          {TABS.map((item, index) => (
            <button
              key={item.id}
              type="button"
              role="tab"
              aria-selected={tab === item.id}
              className={tab === item.id ? 'tco-navbtn active' : 'tco-navbtn'}
              onClick={() => setTab(item.id)}
              onKeyDown={e => {
                if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
                  e.preventDefault()
                  const next = (index + (e.key === 'ArrowRight' ? 1 : -1) + TABS.length) % TABS.length
                  setTab(TABS[next].id)
                }
              }}
            >
              {item.label}
            </button>
          ))}
        </div>

        <div className="tco-body" role="tabpanel">
          {problem && (
            <div className="tco-inline-warn" role="alert">
              <p>{codeMessage(problem)}</p>
              <div className="tco-inline-actions">
                <button type="button" className="tco-btn tco-btn-sm" onClick={() => void retrySave()}>
                  Retry save
                </button>
              </div>
            </div>
          )}

          {tab === 'identity' && <AccountSection showFolder />}
          {tab === 'keybinds' && <KeybindsTab />}
          {tab === 'appearance' && <AppearanceTab registerFlush={registerFlush} />}

          {error && <div className="tco-inline-err" role="alert">{error}</div>}
        </div>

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
            onClick={() => setConfirmReset(v => !v)}
          >
            RESET DEFAULTS
          </button>
          <span className="tco-spacer" />
          <button type="button" className="tco-btn tco-btn-primary" onClick={() => void close()}>
            CLOSE
          </button>
        </div>
      </div>
    </div>
  )
}
