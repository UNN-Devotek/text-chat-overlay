import type { Command, Commands } from '../ipc/types'
import { useStore } from '../ipc/store'
import { formatFault, type OnError } from './faults'

/** Runs a command, reports its failure and tells whether it succeeded. */
export function useRun(onError: OnError) {
  const store = useStore()
  return async function run<K extends Command>(command: K, input: Commands[K][0]): Promise<boolean> {
    onError(null)
    try {
      await store.call(command, input)
      return true
    } catch (err) {
      onError(formatFault(err))
      return false
    }
  }
}
