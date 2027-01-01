import { Channel, invoke, transformCallback } from '@tauri-apps/api/core'
import { inOrder } from './inOrder'
import type { Command, Commands, Id, Update } from './types'

export interface Backend {
  call<K extends Command>(command: K, input: Commands[K][0], accountGeneration: Id): Promise<Commands[K][1]>
  /** Replaces the previous stream. After `onLost` the stream stays silent. */
  subscribe(listener: (update: Update) => void, onLost: () => void): Promise<void>
}

const scoped = new Set<Command>(['preferences', 'navigate', 'draft', 'submit'])

export const tauriBackend: Backend = {
  call: (command, input, accountGeneration) =>
    invoke(command, scoped.has(command) ? { input, accountGeneration } : { input }),
  async subscribe(listener, onLost) {
    const stream = new Channel<Update>()
    // The handler of Tauri holds back every later update without an error when one is lost.
    stream.id = transformCallback(inOrder(listener, onLost))
    await invoke('subscribe', { stream })
  },
}
