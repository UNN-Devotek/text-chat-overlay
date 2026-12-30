import type { Binding, Bounds, Preset } from '../ipc/types'
import { useProjection, useStore } from '../ipc/store'
import { ACTION_META, PRESET_TARGETS, type OnError } from './faults'
import { ShortcutButton } from './controls'
import { useRun } from './run'
import { THEMES } from '../styles/themes'

function formatBounds({ x, y, width, height }: Bounds): string {
  return `${width}×${height} @ ${x !== null && y !== null ? `${x},${y}` : 'default'}`
}

function describe(preset: Preset | undefined): string {
  const theme = THEMES.find(({ id }) => id === preset?.look?.themeId)
  return [preset?.bounds && formatBounds(preset.bounds), theme && `Look: ${theme.label}`].filter(Boolean).join(' · ')
    || '— unsaved —'
}

export function KeybindsTab({ onError }: { onError: OnError }) {
  const store = useStore()
  const keys = useProjection(({ state }) => state.preferences.keys)
  const presets = useProjection(({ state }) => state.preferences.presets)
  const tray = useProjection(({ state }) => state.window.tray)
  const run = useRun(onError)
  const isBound = (action: string) => Boolean(keys.find(key => key.action === action)?.keybind)

  async function commitBinding(binding: Binding) {
    await store.call('binding', { kind: 'commit', binding })
  }

  return (
    <div className="tco-section">
      <h3 className="tco-sec">Keybinds</h3>
      {ACTION_META.map(meta => {
        const current = keys.find(k => k.action === meta.id)
        return (
          <ShortcutButton
            key={meta.id}
            target={meta.id}
            label={meta.label}
            keybind={current?.keybind ?? ''}
            status={current?.status}
            onCommit={commitBinding}
          />
        )
      })}
      <p className="tco-note">
        Click a binding and press your desired key combination. Press Esc to clear it. Unbound keys are hidden from the footer hint bar.
      </p>

      {!tray && !isBound('focus') && !isBound('toggle') && (
        <div className="tco-inline-warn" role="alert">
          Open chat input and Show / hide overlay have no key and there is no tray icon. Bind at least one, or a hidden
          overlay stays hidden.
        </div>
      )}

      <h3 className="tco-sec">Presets</h3>
      <p className="tco-note">
        A preset can move the overlay, change its look, or both with one key. Click SET POS to save the present position
        and size, and SET LOOK to save the present theme, colors, font, scale and transparency.
      </p>
      {PRESET_TARGETS.map((target, index) => {
        const slot = index + 1
        const preset = presets[index]
        const keyEntry = keys.find(k => k.action === target)
        return (
          <div key={target} className="tco-preset">
            <ShortcutButton
              target={target}
              label={`Preset ${slot}`}
              keybind={preset?.keybind ?? keyEntry?.keybind ?? ''}
              status={keyEntry?.status}
              onCommit={commitBinding}
            />
            <div className="tco-inline-actions">
              <button
                type="button"
                className="tco-btn tco-btn-sm"
                aria-label={`Save position to Preset ${slot}`}
                onClick={() => void run('preferences', { kind: 'savePreset', slot })}
              >
                SET POS
              </button>
              <button
                type="button"
                className="tco-btn tco-btn-sm"
                aria-label={`Save look to Preset ${slot}`}
                onClick={() => void run('preferences', { kind: 'saveLook', slot })}
              >
                SET LOOK
              </button>
              {(preset?.bounds || preset?.look) && (
                <>
                  <button
                    type="button"
                    className="tco-btn tco-btn-sm"
                    aria-label={`Recall Preset ${slot}`}
                    onClick={() => void run('preferences', { kind: 'recallPreset', slot })}
                  >
                    Recall
                  </button>
                  <button
                    type="button"
                    className="tco-btn tco-btn-sm"
                    aria-label={`Clear Preset ${slot}`}
                    onClick={() => void run('preferences', { kind: 'clearPreset', slot })}
                  >
                    Clear
                  </button>
                </>
              )}
              <span className="tco-preset-status">{describe(preset)}</span>
            </div>
          </div>
        )
      })}
    </div>
  )
}
