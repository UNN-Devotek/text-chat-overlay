import type { Action, BindingTarget, Fault } from '../ipc/types'
import { codeMessage } from '../shell/messages'

/** `null` clears the message of the panel. */
export type OnError = (message: string | null) => void

export const ACTION_META: readonly { id: Action, label: string, defaultKey: string }[] = [
  { id: 'focus', label: 'Open chat input', defaultKey: 'Insert' },
  { id: 'toggle', label: 'Show / hide overlay', defaultKey: 'Delete' },
  { id: 'settings', label: 'Open settings', defaultKey: 'Home' },
  { id: 'nextChannel', label: 'Cycle channel (next)', defaultKey: 'PageDown' },
  { id: 'prevChannel', label: 'Cycle channel (prev)', defaultKey: 'PageUp' },
  { id: 'clanChat', label: 'Open clan chat', defaultKey: '' },
  { id: 'goGlobal', label: 'Go to Global', defaultKey: '' },
  { id: 'clickThrough', label: 'Toggle click-through', defaultKey: 'End' },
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
