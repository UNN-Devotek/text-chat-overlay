import type { Store } from '../ipc/store'

type Props = { store: Store, text: string, action?: { label: string, run: () => void } }

export function StartupStrip({ store, text, action }: Props) {
  const quiet = () => null
  return (
    <div className="startup" data-drag="">
      <span className="startup-text">{text}</span>
      {action && <button type="button" className="button" onClick={action.run}>{action.label}</button>}
      <button type="button" className="button"
        onClick={() => void store.call('panel', { kind: 'openSettings' }).catch(quiet)}>Settings</button>
      <button type="button" className="button"
        onClick={() => void store.call('surface', { kind: 'minimize' }).catch(quiet)}>Minimize</button>
      <button type="button" className="button"
        onClick={() => void store.call('surface', { kind: 'quit' }).catch(quiet)}>Quit</button>
    </div>
  )
}
