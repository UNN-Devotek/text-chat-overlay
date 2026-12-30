import type { Binding, Bounds } from '../ipc/types'
import { useProjection, useStore } from '../ipc/store'
import { ACTION_META, PRESET_TARGETS, type OnError } from './faults'
import { ShortcutButton } from './controls'
import { useRun } from './run'

function formatBounds(bounds: Bounds | null): string {
  if (!bounds) return '— unsaved —'
  const pos = bounds.x !== null && bounds.y !== null ? `${bounds.x},${bounds.y}` : 'default'
  return `${bounds.width}×${bounds.height} @ ${pos}`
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

      <h3 className="tco-sec">Position presets</h3>
      <p className="tco-note">
        Move and size the overlay, then click SET POS to save that geometry to a preset.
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
              {preset?.bounds && (
                <button
                  type="button"
                  className="tco-btn tco-btn-sm"
                  aria-label={`Recall Preset ${slot}`}
                  onClick={() => void run('preferences', { kind: 'recallPreset', slot })}
                >
                  Recall
                </button>
              )}
              <span className="tco-preset-status">{formatBounds(preset?.bounds ?? null)}</span>
            </div>
          </div>
        )
      })}
    </div>
  )
}
