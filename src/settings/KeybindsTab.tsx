import { useId, useState } from 'react'
import type { Binding, Bounds } from '../ipc/types'
import { useProjection, useStore } from '../ipc/store'
import { ACTION_META, PRESET_TARGETS, formatFault } from './faults'
import { ChipInput, ShortcutButton, Slider, Toggle } from './controls'

function formatBounds(bounds: Bounds | null): string {
  if (!bounds) return '— unsaved —'
  const pos = bounds.x !== null && bounds.y !== null ? `${bounds.x},${bounds.y}` : 'default'
  return `${bounds.width}×${bounds.height} @ ${pos}`
}

export function KeybindsTab() {
  const store = useStore()
  const keys = useProjection(({ state }) => state.preferences.keys)
  const presets = useProjection(({ state }) => state.preferences.presets)
  const notifications = useProjection(({ state }) => state.preferences.notifications)
  const layout = useProjection(({ state }) => state.preferences.layout)

  const [volumeDraft, setVolumeDraft] = useState<number | null>(null)
  const [ignoreDraft, setIgnoreDraft] = useState('')
  const [error, setError] = useState<string | null>(null)
  const ignoreInputId = useId()

  async function commitBinding(binding: Binding) {
    await store.call('binding', { kind: 'commit', binding })
  }

  async function savePreset(slot: number) {
    setError(null)
    try {
      await store.call('preferences', { kind: 'savePreset', slot })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  async function recallPreset(slot: number) {
    setError(null)
    try {
      await store.call('preferences', { kind: 'recallPreset', slot })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  async function editNotifications(
    change:
      | { kind: 'notifyKeywords', value: string[] }
      | { kind: 'notifySoundEnabled', value: boolean }
      | { kind: 'notifySoundVolume', value: number },
  ) {
    setError(null)
    try {
      await store.call('preferences', { kind: 'edit', change })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  async function addIgnore() {
    const trimmed = ignoreDraft.trim()
    if (!trimmed) return
    setError(null)
    try {
      await store.call('navigate', { kind: 'ignore', sender: trimmed })
      setIgnoreDraft('')
    } catch (err) {
      setError(formatFault(err))
    }
  }

  async function removeIgnore(sender: string) {
    setError(null)
    try {
      await store.call('navigate', { kind: 'unignore', sender })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  const volume = volumeDraft ?? notifications.notifySoundVolume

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
                onClick={() => void savePreset(slot)}
              >
                SET POS
              </button>
              {preset?.bounds && (
                <button
                  type="button"
                  className="tco-btn tco-btn-sm"
                  aria-label={`Recall Preset ${slot}`}
                  onClick={() => void recallPreset(slot)}
                >
                  Recall
                </button>
              )}
              <span className="tco-preset-status">{formatBounds(preset?.bounds ?? null)}</span>
            </div>
          </div>
        )
      })}

      <h3 className="tco-sec">Notifications</h3>
      <ChipInput
        label="Notify keywords"
        placeholder="Add a word to watch for…"
        values={notifications.notifyKeywords}
        minLength={2}
        caseInsensitive
        onChange={value => void editNotifications({ kind: 'notifyKeywords', value })}
      />
      <p className="tco-note">
        Press Enter or Tab to add a keyword. Matches word-start prefixes case-insensitively in decoded message text.
      </p>
      <Toggle
        label="Play a sound on mentions and keywords"
        checked={notifications.notifySoundEnabled}
        onChange={value => void editNotifications({ kind: 'notifySoundEnabled', value })}
      />
      <Slider
        label="Notification volume"
        min={0}
        max={1}
        step={0.01}
        value={volume}
        format={v => `${Math.round(v * 100)}%`}
        onInput={v => setVolumeDraft(v)}
        onCommit={v => {
          setVolumeDraft(null)
          void editNotifications({ kind: 'notifySoundVolume', value: v })
        }}
      />

      <h3 className="tco-sec">Ignored players</h3>
      {layout === null ? (
        <p className="tco-note">Sign in to manage ignored players.</p>
      ) : (
        <>
          <div className="tco-row">
            <label className="tco-lbl" htmlFor={ignoreInputId}>Ignore sender by exact name</label>
            <div className="tco-line">
              <input
                id={ignoreInputId}
                type="text"
                className="tco-input"
                value={ignoreDraft}
                placeholder="Exact player name…"
                onChange={e => setIgnoreDraft(e.target.value)}
                onKeyDown={e => {
                  if (e.key === 'Enter') {
                    e.preventDefault()
                    void addIgnore()
                  }
                }}
              />
              <button
                type="button"
                className="tco-btn"
                disabled={!ignoreDraft.trim()}
                onClick={() => void addIgnore()}
              >
                Ignore
              </button>
            </div>
          </div>
          {layout.ignoredSenders.length > 0 && (
            <div className="tco-chips" aria-label="Ignored players list">
              {layout.ignoredSenders.map(sender => (
                <span key={sender} className="tco-chip">
                  <span>{sender}</span>
                  <button
                    type="button"
                    className="tco-chip-x"
                    aria-label={`Unignore ${sender}`}
                    onClick={() => void removeIgnore(sender)}
                  >
                    ×
                  </button>
                </span>
              ))}
            </div>
          )}
          <p className="tco-note">
            Matches exact trimmed sender names locally. A player who renames bypasses this filter, and namesakes can be hidden.
          </p>
        </>
      )}

      {error && <div className="tco-inline-err" role="alert">{error}</div>}
    </div>
  )
}
