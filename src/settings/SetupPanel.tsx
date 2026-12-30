import { useEffect, useRef, useState } from 'react'
import type { Binding, BindingTarget } from '../ipc/types'
import { useProjection, useStore } from '../ipc/store'
import { AccountSection, FolderControls } from './AccountSection'
import { Channels, Colors, IdleBehavior, LiveStatus, OpacityAndScale, ThemeAndFont, Timestamps, WindowSize } from './AppearanceSections'
import { BridgeModeSection } from './BridgeModeSection'
import { ShortcutButton } from './controls'
import { Dialog } from './Dialog'
import { useEdits } from './edits'
import { ACTION_META, bindingTargetLabel, formatFault } from './faults'
import { useRun } from './run'
import { TabBar, type Tab } from './TabBar'
import { needsRegistration } from '../shell/messages'

type Step = 1 | 2 | 3
type TabId = 'look' | 'chat' | 'window' | 'keys'

const TABS: readonly Tab<TabId>[] = [
  { id: 'look', label: 'Look' },
  { id: 'chat', label: 'Chat' },
  { id: 'window', label: 'Window' },
  { id: 'keys', label: 'Keys' },
]

function InGameSteps() {
  return (
    <>
      <h3 className="tco-sec">Turn it on in the game instead</h3>
      <ol className="tco-note tco-guide">
        <li>Install xScal and the Text Chat mod from Nexus Mods, if you do not have them yet.</li>
        <li>Start Fallout 76. In the main menu select <b>XSCAL PLUGINS</b>, right below Settings.</li>
        <li>Select <b>Text Chat</b> and set <b>Bridge mode</b> to ON.</li>
        <li>Restart the game.</li>
      </ol>
    </>
  )
}

export function SetupPanel() {
  const store = useStore()
  const account = useProjection(({ state }) => state.account)
  const keys = useProjection(({ state }) => state.preferences.keys)
  const presets = useProjection(({ state }) => state.preferences.presets)
  const platform = useProjection(({ state }) => state.build.platform)
  const tray = useProjection(({ state }) => state.window.tray)

  const [step, setStep] = useState<Step>(1)
  const [tab, setTab] = useState<TabId>('look')
  const [drafts, setDrafts] = useState<Record<string, Binding>>(() => {
    const map: Record<string, Binding> = {}
    for (const meta of ACTION_META) {
      const existing = keys.find(k => k.action === meta.id)
      map[meta.id] = {
        action: meta.id,
        keybind: existing ? existing.keybind : meta.defaultKey,
        accepted: existing !== undefined,
      }
    }
    return map
  })
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const run = useRun(setError)
  const edits = useEdits(setError)

  function goTo(next: Step) {
    setError(null)
    setStep(next)
  }

  async function close() {
    setError(null)
    if (await edits.flush()) await run('panel', { kind: 'close' })
  }

  const hasUsableAccount = account.selected !== null && account.status === 'ready'
  const wasUsable = useRef(hasUsableAccount)
  useEffect(() => {
    // The player waits in the game or on the web page for the account, so the setup goes on by itself.
    if (hasUsableAccount && !wasUsable.current) setStep(current => current === 1 ? 2 : current)
    wasUsable.current = hasUsableAccount
  }, [hasUsableAccount])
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

  async function updateDraft(binding: Binding) {
    const owner = findConflict(binding.action, binding.keybind)
    if (owner) {
      throw { code: 'conflict', owner }
    }
    setDrafts(prev => ({ ...prev, [binding.action]: binding }))
    await store.call('binding', { kind: 'cancel' }).catch(() => {})
  }

  const focusBound = Boolean(drafts.focus?.keybind)
  const toggleBound = Boolean(drafts.toggle?.keybind)
  const recoveryWarning = !focusBound && !toggleBound && !tray

  async function finish() {
    setBusy(true)
    setError(null)
    try {
      if (!await edits.flush()) return
      const bindings = ACTION_META.map(meta => drafts[meta.id])
      await store.call('panel', { kind: 'finish', bindings })
    } catch (err) {
      setError(formatFault(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog title="Setup" closeLabel="Close setup" onClose={() => void close()}>
      <div className="tco-steps" aria-label="Setup steps">
        <span className={step === 1 ? 'tco-step active' : 'tco-step'}>1. Account</span>
        <span className={step === 2 ? 'tco-step active' : 'tco-step'}>2. Bridge mode</span>
        <span className={step === 3 ? 'tco-step active' : 'tco-step'}>3. Customize</span>
      </div>

      {step === 3 && (
        <TabBar
          label="Customize"
          tabs={TABS}
          selected={tab}
          onSelect={id => {
            setError(null)
            setTab(id)
          }}
        />
      )}

      <div key={`${step} ${tab}`} className="tco-body" role={step === 3 ? 'tabpanel' : undefined}>
        {step === 1 && (
          <>
            <AccountSection showFolder={!hasUsableAccount} onError={setError} />
            {needsRegistration(account) && <BridgeModeSection onError={setError} />}
            {!hasUsableAccount && account.canSignIn && (
              <p className="tco-note">
                Sign in, or choose the game folder if you already signed in with the Text Chat mod.
              </p>
            )}
          </>
        )}

        {step === 2 && (
          <>
            {account.selectedRoot === null && <FolderControls onError={setError} />}
            <BridgeModeSection onError={setError} />
            <InGameSteps />
            {needsRootChoice && (
              <div className="tco-inline-warn" role="alert">
                Multiple Fallout 76 installations were found. Select the one you play.
              </div>
            )}
          </>
        )}

        {step === 3 && tab === 'look' && (
          <div className="tco-section">
            <ThemeAndFont edits={edits} />
            <Colors edits={edits} />
            <OpacityAndScale edits={edits} />
          </div>
        )}
        {step === 3 && tab === 'chat' && (
          <div className="tco-section">
            <Timestamps edits={edits} />
            <LiveStatus edits={edits} />
            <Channels edits={edits} onError={setError} />
          </div>
        )}
        {step === 3 && tab === 'window' && (
          <div className="tco-section">
            <WindowSize />
            <IdleBehavior edits={edits} />
          </div>
        )}
        {step === 3 && tab === 'keys' && (
          <>
            <p className="tco-note">
              Click a key and press the new one. Esc clears it. Pick keys that the game and its chat do not use.
              They also work while you play with a controller.
              {platform === 'windows' && ' Windows reserves F12.'}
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
                  status={live?.keybind === current?.keybind ? live?.status : undefined}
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
      </div>

      {error && <div className="tco-inline-err" role="alert">{error}</div>}

      <div className="tco-footer">
        {step > 1 && (
          <button
            type="button"
            className="tco-btn"
            disabled={busy}
            onClick={() => goTo(step === 3 ? 2 : 1)}
          >
            Back
          </button>
        )}
        <span className="tco-spacer" />
        {step === 1 && !hasUsableAccount && <span className="tco-note" role="status">Waiting for your account…</span>}
        {step === 1 && (
          <button
            type="button"
            className="tco-btn tco-btn-primary"
            disabled={!hasUsableAccount}
            onClick={() => goTo(2)}
          >
            Next
          </button>
        )}
        {step === 2 && (
          <button type="button" className="tco-btn tco-btn-primary" onClick={() => goTo(3)}>Next</button>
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
    </Dialog>
  )
}
