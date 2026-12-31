import { useEffect, useRef, useState } from 'react'
import { useProjection } from '../ipc/store'
import { needsRegistration } from '../shell/messages'
import { AccountSection, FolderControls } from './AccountSection'
import { BridgeModeSection } from './BridgeModeSection'
import { Dialog } from './Dialog'
import { useEdits } from './edits'
import { useRun } from './run'
import { SettingsPages } from './SettingsPages'

const PAGES = ['Account', 'Bridge mode', 'Settings'] as const
const LAST = PAGES.length - 1

function InGameSteps() {
  return (
    <>
      <h3 className="tco-sec">Turn it on in the game instead</h3>
      <ol className="tco-note tco-guide">
        <li>Install xScal and the Text Chat mod from Nexus Mods, if you do not have them yet.</li>
        <li>Start Fallout 76. In the main menu select <b>XSCAL PLUGINS</b>, right below Settings.</li>
        <li>Select <b>Text Chat</b> and set <b>Bridge mode</b> to ON.</li>
        <li>From the main menu, enter a world. If you were already in one, restart the game first.</li>
      </ol>
    </>
  )
}

export function SetupPanel() {
  const account = useProjection(({ state }) => state.account)
  const [page, setPage] = useState(0)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const run = useRun(setError)
  const edits = useEdits(setError)

  const hasUsableAccount = account.selected !== null && account.status === 'ready'
  const needsRootChoice = account.roots.length > 1 && account.selectedRoot === null
  const wasUsable = useRef(hasUsableAccount)
  useEffect(() => {
    // The player waits in the game or on the web page for the account, so the setup goes on by itself.
    if (hasUsableAccount && !wasUsable.current) setPage(current => Math.max(current, 1))
    wasUsable.current = hasUsableAccount
  }, [hasUsableAccount])

  function turn(pages: 1 | -1) {
    setError(null)
    setPage(page + pages)
  }

  async function end(kind: 'close' | 'finish') {
    setBusy(true)
    setError(null)
    if (await edits.flush()) await run('panel', { kind })
    setBusy(false)
  }

  const pages = (
    <div className="tco-pages" role="group" aria-label="Setup pages">
      <button type="button" className="tco-page-arrow" aria-label="Previous page" disabled={page === 0}
        onClick={() => turn(-1)}>◀</button>
      <span aria-live="polite">{PAGES[page]}</span>
      <button type="button" className="tco-page-arrow" aria-label="Next page" disabled={page === LAST}
        onClick={() => turn(1)}>▶</button>
    </div>
  )

  return (
    <Dialog title="Setup" center={pages} closeLabel="Close setup" onClose={() => void end('close')}>
      {page === LAST
        ? <SettingsPages edits={edits} error={error} onError={setError}
            end={{ label: 'FINISH', busy, run: () => void end('finish') }} />
        : <>
          <div key={page} className="tco-body">
            {page === 0 && (
              <>
                <AccountSection showFolder={!hasUsableAccount} onError={setError} />
                {needsRegistration(account) && <BridgeModeSection onError={setError} />}
                {needsRegistration(account) && (
                  <p className="tco-note">
                    You can also finish the setup now, while the game is closed, and link your account later.
                  </p>
                )}
                {!hasUsableAccount && account.canSignIn && (
                  <p className="tco-note">
                    Sign in, or choose the game folder if you already signed in with the Text Chat mod.
                  </p>
                )}
              </>
            )}
            {page === 1 && (
              <>
                {account.selectedRoot === null && <FolderControls onError={setError} />}
                <BridgeModeSection onError={setError} />
                {needsRegistration(account)
                  ? <p className="tco-note">
                    Link your account first. The Text Chat mod cannot do it while bridge mode is on. You find bridge
                    mode later under Settings, General.
                  </p>
                  : <InGameSteps />}
                {needsRootChoice && (
                  <div className="tco-inline-warn" role="alert">
                    Multiple Fallout 76 installations were found. Select the one you play.
                  </div>
                )}
              </>
            )}
          </div>
          {error && <div className="tco-inline-err" role="alert">{error}</div>}
          <div className="tco-footer">
            <button type="button" className="tco-btn" onClick={() => void run('surface', { kind: 'quit' })}>Quit</button>
            <span className="tco-spacer" />
            {page === 0 && needsRegistration(account) && <span className="tco-note" role="status">Waiting for your account…</span>}
            <button type="button" className="tco-btn tco-btn-primary" onClick={() => turn(1)}>
              Next
            </button>
          </div>
        </>}
    </Dialog>
  )
}
