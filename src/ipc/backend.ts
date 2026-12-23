import { Channel, invoke } from '@tauri-apps/api/core'
import type { Command, Commands, Id, Update } from './types'

export interface Backend {
  call<K extends Command>(command: K, input: Commands[K][0], accountGeneration: Id): Promise<Commands[K][1]>
  /** Replaces the previous stream. */
  subscribe(listener: (update: Update) => void): Promise<void>
}

const scoped = new Set<Command>(['preferences', 'navigate', 'draft', 'submit'])

export const tauriBackend: Backend = {
  call: (command, input, accountGeneration) =>
    invoke(command, scoped.has(command) ? { input, accountGeneration } : { input }),
  async subscribe(listener) {
    const stream = new Channel<Update>()
    stream.onmessage = listener
    await invoke('subscribe', { stream })
  },
}
