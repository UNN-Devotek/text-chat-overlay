import type { Store } from '../ipc/store'

export function StartupStrip({ store, text, onReload }: { store: Store, text: string, onReload?: () => void }) {
  const quiet = () => null
  return (
    <div className="startup" data-drag="">
      <span className="startup-text">{text}</span>
      {onReload && <button type="button" className="button" onClick={onReload}>Reload</button>}
      <button type="button" className="button"
        onClick={() => void store.call('panel', { kind: 'openSettings' }).catch(quiet)}>Settings</button>
      <button type="button" className="button"
        onClick={() => void store.call('surface', { kind: 'minimize' }).catch(quiet)}>Minimize</button>
      <button type="button" className="button"
        onClick={() => void store.call('surface', { kind: 'quit' }).catch(quiet)}>Quit</button>
    </div>
  )
}
