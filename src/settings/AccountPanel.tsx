import { useState } from 'react'
import { AccountSection } from './AccountSection'
import { Dialog } from './Dialog'
import { useRun } from './run'

export function AccountPanel() {
  const [error, setError] = useState<string | null>(null)
  const run = useRun(setError)
  const close = () => void run('panel', { kind: 'close' })

  return (
    <Dialog title="Account" closeLabel="Close account panel" onClose={close}>
      <div className="tco-body">
        <AccountSection showFolder onError={setError} />
      </div>

      {error && <div className="tco-inline-err" role="alert">{error}</div>}

      <div className="tco-footer">
        <span className="tco-spacer" />
        <button type="button" className="tco-btn tco-btn-primary" onClick={close}>
          CLOSE
        </button>
      </div>
    </Dialog>
  )
}
