import { useState } from 'react'
import { useProjection } from '../ipc/store'
import { Dialog } from './Dialog'
import { useEdits } from './edits'
import { useRun } from './run'
import { SettingsPages } from './SettingsPages'

export function SettingsPanel() {
  const version = useProjection(({ state }) => state.build.version)
  const [error, setError] = useState<string | null>(null)
  const run = useRun(setError)
  const edits = useEdits(setError)

  async function close() {
    setError(null)
    if (await edits.flush()) await run('panel', { kind: 'close' })
  }

  return (
    <Dialog title="Settings" detail={`v${version}`} closeLabel="Close settings" onClose={() => void close()}>
      <SettingsPages edits={edits} error={error} onError={setError} end={{ label: 'CLOSE', run: () => void close() }} />
    </Dialog>
  )
}
