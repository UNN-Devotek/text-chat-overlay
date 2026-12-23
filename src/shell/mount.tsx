import { Component, useSyncExternalStore, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import type { Backend } from '../ipc/backend'
import { StoreContext, createStore, type Store } from '../ipc/store'
import '../styles/tokens.css'
import { App } from './App'
import { observeDrag } from './gesture'
import './shell.css'
import { StartupStrip } from './StartupStrip'

class ErrorScreen extends Component<{ store: Store, children: ReactNode }, { failed: boolean }> {
  state = { failed: false }
  static getDerivedStateFromError() {
    return { failed: true }
  }
  render() {
    if (!this.state.failed) return this.props.children
    return <StartupStrip store={this.props.store} text="The interface stopped." action={{ label: 'Reload', run: () => location.reload() }} />
  }
}

function Root({ store }: { store: Store }) {
  const failed = useSyncExternalStore(store.watch, store.failed)
  const ready = useSyncExternalStore(store.watch, () => store.get() !== null)
  if (failed) {
    return <StartupStrip store={store} text="Could not start the interface."
      action={{ label: 'Retry', run: () => void store.start() }} />
  }
  if (!ready) return <StartupStrip store={store} text="Starting…" />
  return <ErrorScreen store={store}><StoreContext value={store}><App /></StoreContext></ErrorScreen>
}

export function mount(backend: Backend) {
  const element = document.getElementById('root')
  if (!element) throw new Error('Missing root element')
  const store = createStore(backend)
  const root = createRoot(element)
  root.render(<Root store={store} />)
  const stopDrag = observeDrag(store)
  void store.start()
  return () => {
    stopDrag()
    root.unmount()
  }
}
