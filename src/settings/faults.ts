import type { Action, BindingTarget, Fault } from '../ipc/types'
import { codeMessage } from '../shell/messages'

/** `null` clears the message of the panel. */
export type OnError = (message: string | null) => void

export const ACTION_META: readonly { id: Action, label: string }[] = [
  { id: 'focus', label: 'Open chat input' },
  { id: 'toggle', label: 'Show / hide overlay' },
  { id: 'settings', label: 'Open settings' },
  { id: 'nextChannel', label: 'Cycle channel (next)' },
  { id: 'prevChannel', label: 'Cycle channel (prev)' },
  { id: 'clanChat', label: 'Open clan chat' },
  { id: 'goGlobal', label: 'Go to Global' },
  { id: 'clickThrough', label: 'Toggle click-through' },
]

export const PRESET_TARGETS: readonly BindingTarget[] = [
  'preset1', 'preset2', 'preset3', 'preset4', 'preset5', 'preset6', 'preset7', 'preset8',
]

export function bindingTargetLabel(target: BindingTarget): string {
  const action = ACTION_META.find(item => item.id === target)
  if (action) return action.label
  const slot = target.replace('preset', '')
  return `Preset ${slot}`
}

export function isFault(error: unknown): error is Fault {
  return Boolean(error && typeof error === 'object' && 'code' in error)
}

export function formatFault(error: unknown): string {
  if (isFault(error) && error.code === 'conflict' && error.owner) {
    return `Already assigned to ${bindingTargetLabel(error.owner)}.`
  }
  return (isFault(error) && codeMessage(error.code)) || 'Request failed. Try again.'
}
