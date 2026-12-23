import { useCallback, useEffect, useState } from 'react'
import { useStore } from '../ipc/store'
import { AccountSection } from './AccountSection'
import { formatFault } from './faults'

export function AccountPanel() {
  const store = useStore()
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

  return (
    <div
      className="tco-backdrop"
      onMouseDown={e => {
        if (e.target === e.currentTarget) void close()
      }}
    >
      <div className="tco-panel" role="dialog" aria-modal="true" aria-labelledby="tco-account-title">
        <div className="tco-head">
          <h2 id="tco-account-title" className="tco-title">Account</h2>
          <button
            type="button"
            className="tco-head-close"
            aria-label="Close account panel"
            onClick={() => void close()}
          >
            ×
          </button>
        </div>

        <div className="tco-body">
          <AccountSection showFolder />
          {error && <div className="tco-inline-err" role="alert">{error}</div>}
        </div>

        <div className="tco-footer">
          <span className="tco-spacer" />
          <button type="button" className="tco-btn tco-btn-primary" onClick={() => void close()}>
            CLOSE
          </button>
        </div>
      </div>
    </div>
  )
}
