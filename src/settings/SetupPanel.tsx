import { useCallback, useEffect, useState } from 'react'
import type { Binding, BindingTarget } from '../ipc/types'
import { useProjection, useStore } from '../ipc/store'
import { AccountSection, FolderControls } from './AccountSection'
import { ShortcutButton } from './controls'
import { ACTION_META, bindingTargetLabel, formatFault } from './faults'

type Step = 1 | 2 | 3

export function SetupPanel() {
  const store = useStore()
  const account = useProjection(({ state }) => state.account)
  const keys = useProjection(({ state }) => state.preferences.keys)
  const presets = useProjection(({ state }) => state.preferences.presets)
  const platform = useProjection(({ state }) => state.build.platform)
  const tray = useProjection(({ state }) => state.window.tray)

  const [step, setStep] = useState<Step>(1)
  const [drafts, setDrafts] = useState<Record<string, Binding>>(() => {
    const map: Record<string, Binding> = {}
    for (const meta of ACTION_META) {
      const existing = keys.find(k => k.action === meta.id)
      map[meta.id] = {
        action: meta.id,
        keybind: existing ? existing.keybind : meta.defaultKey,
        accepted: false,
      }
    }
    return map
  })
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const close = useCallback(async () => {
    setError(null)
    try {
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

  const hasUsableAccount = account.selected !== null && account.status === 'ready'
  const needsRootChoice = account.roots.length > 1 && account.selectedRoot === null

  function findConflict(action: BindingTarget, keybind: string): BindingTarget | null {
    if (!keybind) return null
    for (const entry of Object.values(drafts)) {
      if (entry.action !== action && entry.keybind === keybind) return entry.action
    }
    for (let i = 0; i < presets.length; i += 1) {
      const target = `preset${i + 1}` as BindingTarget
      if (target !== action && presets[i]?.keybind === keybind) return target
    }
    return null
  }

  function updateDraft(binding: Binding) {
    const owner = findConflict(binding.action, binding.keybind)
    if (owner) {
      throw { code: 'conflict', owner }
    }
    setDrafts(prev => ({ ...prev, [binding.action]: binding }))
    void store.call('binding', { kind: 'cancel' }).catch(() => {})
  }

  const focusBound = Boolean(drafts.focus?.keybind)
  const toggleBound = Boolean(drafts.toggle?.keybind)
  const recoveryWarning = !focusBound && !toggleBound && !tray

  async function finish() {
    setBusy(true)
    setError(null)
    try {
      const bindings = ACTION_META.map(meta => drafts[meta.id])
      await store.call('panel', { kind: 'finish', bindings })
    } catch (err) {
      setError(formatFault(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="tco-backdrop">
      <div className="tco-panel" role="dialog" aria-modal="true" aria-labelledby="tco-setup-title">
        <div className="tco-head">
          <h2 id="tco-setup-title" className="tco-title">Setup</h2>
          <button
            type="button"
            className="tco-head-close"
            aria-label="Close setup"
            onClick={() => void close()}
          >
            ×
          </button>
        </div>

        <div className="tco-steps" aria-label="Setup steps">
          <span className={step === 1 ? 'tco-step active' : 'tco-step'}>1. Sign in</span>
          <span className={step === 2 ? 'tco-step active' : 'tco-step'}>2. Server bridge</span>
          <span className={step === 3 ? 'tco-step active' : 'tco-step'}>3. Choose keys</span>
        </div>

        <div className="tco-body">
          {step === 1 && (
            <>
              <AccountSection showFolder={false} />
              {!hasUsableAccount && (
                <p className="tco-note">
                  Sign in or choose a usable account to continue.
                </p>
              )}
            </>
          )}

          {step === 2 && (
            <>
              <p className="tco-note">
                Only Local, Party and Server sends need the optional server bridge mod. All other channels work without it.
              </p>
              <FolderControls />
              {needsRootChoice && (
                <div className="tco-inline-warn" role="alert">
                  Multiple Fallout 76 installations were found. Select one above or skip this step.
                </div>
              )}
            </>
          )}

          {step === 3 && (
            <>
              <p className="tco-note">
                Choose separate overlay shortcuts and in-game mod chat keys so they do not compete.
                {platform === 'windows'
                  ? ' On Windows, registered shortcuts are captured from ordinary game input, and F12 is reserved by the OS.'
                  : ' On Linux, global shortcuts require X11 or XWayland and may conflict with compositor grabs.'}
              </p>
              {ACTION_META.map(meta => {
                const current = drafts[meta.id]
                const live = keys.find(k => k.action === meta.id)
                return (
                  <ShortcutButton
                    key={meta.id}
                    target={meta.id}
                    label={meta.label}
                    keybind={current?.keybind ?? ''}
                    status={live?.status}
                    onCommit={updateDraft}
                  />
                )
              })}
              {recoveryWarning && (
                <div className="tco-inline-warn" role="alert">
                  Both {bindingTargetLabel('focus')} and {bindingTargetLabel('toggle')} are unbound and no tray icon is available. Bind at least one key so you can restore a hidden overlay.
                </div>
              )}
            </>
          )}

          {error && <div className="tco-inline-err" role="alert">{error}</div>}
        </div>

        <div className="tco-footer">
          {step > 1 && (
            <button
              type="button"
              className="tco-btn"
              disabled={busy}
              onClick={() => {
                setError(null)
                setStep(step === 3 ? 2 : 1)
              }}
            >
              Back
            </button>
          )}
          <span className="tco-spacer" />
          {step === 1 && (
            <button
              type="button"
              className="tco-btn tco-btn-primary"
              disabled={!hasUsableAccount}
              onClick={() => {
                setError(null)
                setStep(2)
              }}
            >
              Next
            </button>
          )}
          {step === 2 && (
            <>
              <button
                type="button"
                className="tco-btn"
                onClick={() => {
                  setError(null)
                  setStep(3)
                }}
              >
                Skip
              </button>
              <button
                type="button"
                className="tco-btn tco-btn-primary"
                disabled={needsRootChoice}
                onClick={() => {
                  setError(null)
                  setStep(3)
                }}
              >
                Next
              </button>
            </>
          )}
          {step === 3 && (
            <button
              type="button"
              className="tco-btn tco-btn-primary"
              disabled={busy}
              onClick={() => void finish()}
            >
              Finish
            </button>
          )}
        </div>
      </div>
    </div>
  )
}
