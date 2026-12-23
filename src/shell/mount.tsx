import { useSyncExternalStore } from 'react'
import { createRoot } from 'react-dom/client'
import type { Backend } from '../ipc/backend'
import { StoreContext, createStore, type Store } from '../ipc/store'
import { App } from './App'

function Root({ store }: { store: Store }) {
  const ready = useSyncExternalStore(store.watch, () => store.get() !== null)
  return ready && <StoreContext value={store}><App /></StoreContext>
}

export function mount(backend: Backend) {
  const element = document.getElementById('root')
  if (!element) throw new Error('Missing root element')
  const store = createStore(backend)
  createRoot(element).render(<Root store={store} />)
  void store.start()
}
