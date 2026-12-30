import { useState } from 'react'
import { useProjection } from '../ipc/store'
import { codeMessage } from '../shell/messages'
import { AppearanceTab } from './AppearanceTab'
import type { Edits } from './edits'
import { formatFault, type OnError } from './faults'
import { GeneralTab } from './GeneralTab'
import { KeybindsTab } from './KeybindsTab'
import { useRun } from './run'
import { TabBar, type Tab } from './TabBar'

type TabId = 'general' | 'keybinds' | 'appearance'

const TABS: readonly Tab<TabId>[] = [
  { id: 'general', label: 'General' },
  { id: 'keybinds', label: 'Keybinds' },
  { id: 'appearance', label: 'Appearance' },
]

let lastTab: TabId = 'general'

type Props = {
  edits: Edits
  error: string | null
  onError: OnError
  /** The button that ends the panel. */
  end: { label: string, busy?: boolean, run: () => void }
}

/** All settings, for the settings panel and the last page of the setup. */
export function SettingsPages({ edits, error, onError, end }: Props) {
  const problem = useProjection(({ state }) => state.preferences.problem)
  const [tab, setTab] = useState(lastTab)
  const [confirmReset, setConfirmReset] = useState(false)
  const run = useRun(onError)

  const selectTab = (id: TabId) => {
    onError(null)
    setTab(lastTab = id)
  }

  async function resetDefaults() {
    onError(null)
    setConfirmReset(false)
    try {
      await edits.resetDefaults()
    } catch (err) {
      onError(formatFault(err))
    }
  }

  return (
    <>
      <TabBar label="Settings sections" tabs={TABS} selected={tab} onSelect={selectTab} />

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
                <button type="button" className="tco-btn tco-btn-sm" onClick={() => void run('preferences', { kind: 'retrySave' })}>
                  Retry save
                </button>
              </div>
            )}
          </div>
        )}

        {tab === 'general' && <GeneralTab edits={edits} onError={onError} />}
        {tab === 'keybinds' && <KeybindsTab onError={onError} />}
        {tab === 'appearance' && <AppearanceTab edits={edits} onError={onError} />}
        <p className="tco-disclaimer">
          Unofficial fan project — not affiliated with, endorsed, or sponsored by Bethesda Softworks or ZeniMax Media. Fallout® is a trademark of ZeniMax Media, Inc.
        </p>
        <p className="tco-note">
          <button type="button" className="tco-link" onClick={() => void run('open_link', { kind: 'documents' })}>
            Guide and licenses
          </button>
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
            onError(null)
            setConfirmReset(v => !v)
          }}
        >
          RESET DEFAULTS
        </button>
        <span className="tco-spacer" />
        <button type="button" className="tco-btn tco-btn-primary" disabled={end.busy} onClick={end.run}>
          {end.label}
        </button>
      </div>
    </>
  )
}
