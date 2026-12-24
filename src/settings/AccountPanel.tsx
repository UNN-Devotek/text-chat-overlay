import { useState } from 'react'
import { useStore } from '../ipc/store'
import { AccountSection } from './AccountSection'
import { BridgeModSection } from './BridgeModSection'
import { Dialog } from './Dialog'
import { formatFault } from './faults'

export function AccountPanel() {
  const store = useStore()
  const [error, setError] = useState<string | null>(null)

  async function close() {
    setError(null)
    try {
      await store.call('panel', { kind: 'close' })
    } catch (err) {
      setError(formatFault(err))
    }
  }

  return (
    <Dialog title="Account" closeLabel="Close account panel" onClose={() => void close()}>
      <div className="tco-body">
        <AccountSection showFolder onError={setError} />
        <BridgeModSection onError={setError} />
      </div>

      {error && <div className="tco-inline-err" role="alert">{error}</div>}

      <div className="tco-footer">
        <span className="tco-spacer" />
        <button type="button" className="tco-btn tco-btn-primary" onClick={() => void close()}>
          CLOSE
        </button>
      </div>
    </Dialog>
  )
}
