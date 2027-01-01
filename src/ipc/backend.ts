import { invoke, transformCallback } from '@tauri-apps/api/core'
import { inOrder } from './inOrder'
import type { Command, Commands, Id, Update } from './types'

export interface Backend {
  call<K extends Command>(command: K, input: Commands[K][0], accountGeneration: Id): Promise<Commands[K][1]>
  /** Replaces the previous stream. After `onLost` the stream stays silent. */
  subscribe(listener: (update: Update) => void, onLost: () => void): Promise<void>
}

const scoped = new Set<Command>(['preferences', 'navigate', 'draft', 'submit'])

/** The argument of a `Channel` in Rust. */
const channel = (callback: number) => `__CHANNEL__:${callback}`

type Internals = { __TAURI_INTERNALS__: { unregisterCallback(id: number): void } }
let callback: number | undefined

export const tauriBackend: Backend = {
  call: (command, input, accountGeneration) =>
    invoke(command, scoped.has(command) ? { input, accountGeneration } : { input }),
  async subscribe(listener, onLost) {
    if (callback !== undefined) (window as unknown as Internals).__TAURI_INTERNALS__.unregisterCallback(callback)
    // The `Channel` of Tauri holds back every later update without an error when one is lost.
    callback = transformCallback(inOrder(listener, onLost))
    await invoke('subscribe', { stream: channel(callback) })
  },
}
