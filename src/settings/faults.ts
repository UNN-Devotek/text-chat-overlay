import type { Action, BindingTarget, Code, Fault } from '../ipc/types'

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

export const GAME_CHANNELS: readonly { id: number, label: string, defaultColor: string | null }[] = [
  { id: 1, label: 'Global', defaultColor: '#C8A840' },
  { id: 3, label: 'Trade', defaultColor: '#4A9FE0' },
  { id: 6, label: 'Event', defaultColor: '#50C878' },
  { id: 0, label: 'Local', defaultColor: null },
  { id: 4, label: 'Party', defaultColor: null },
  { id: 7, label: 'Server', defaultColor: null },
]

export const CLAN_CHANNEL = { id: 5, label: 'Clan', defaultColor: null as string | null }

export function bindingTargetLabel(target: BindingTarget): string {
  const action = ACTION_META.find(item => item.id === target)
  if (action) return action.label
  const slot = target.replace('preset', '')
  return `Preset ${slot}`
}

const CODE_MESSAGES: Record<Code, string> = {
  denied: 'Action not permitted in the current state.',
  invalid: 'Invalid value. Check your input and try again.',
  stale: 'State changed. Refreshing…',
  busy: 'Another action is in progress. Try again.',
  closing: 'The overlay is closing.',
  disconnected: 'Not connected to chat.',
  unavailable: 'This action is currently unavailable.',
  storage: 'Could not save changes. Check permissions and retry.',
  cancelled: 'Action cancelled.',
  conflict: 'That shortcut is already assigned.',
  warning: 'That key is used by Fallout 76. Confirm to bind it anyway.',
  native: 'The operating system rejected this request.',
  offline: 'Offline. Check your connection and try again.',
  tooLong: 'Value is too long.',
  wrongTarget: 'Target changed. Try again.',
  unwritten: 'Message could not be written.',
  uncertain: 'Result could not be confirmed.',
  usage: 'Invalid command usage.',
  noReplyPeer: 'No recent whisper peer to reply to.',
  noBridge: 'Server bridge is not connected.',
  noGameRoute: 'Game channel is not currently available.',
  gameNotRunning: 'Fallout 76 is not running.',
  notQueueable: 'Cannot queue this message while offline.',
  unconfigured: 'This build has no configured relay or sign-in service.',
  slowSignIn: 'Sign-in is taking longer than expected. You can retry.',
  rateLimited: 'Too many attempts. Wait a moment and try again.',
  transport: 'Connection failed. Check your network and try again.',
  certificate: 'Secure connection failed.',
  protocol: 'Unexpected response from the chat server.',
  unsupportedMessage: 'Unsupported server message.',
  readOnly: 'File is read-only. Check file permissions and retry.',
  corrupt: 'Saved settings were corrupted and reset to defaults.',
  incompatible: 'Saved settings use a newer format and cannot be overwritten.',
  focusDenied: 'Could not focus the overlay window.',
  inputGrab: 'Exclusive input grab detected.',
  renewed: 'Sign-in renewed.',
  sentCommand: 'Sent command to server.',
  deliveryUnconfirmed: 'Delivery unconfirmed. Check chat before sending again.',
  missedMessages: 'Some messages may have been missed while offline.',
  signInFailed: 'Sign-in failed. Try again.',
}

export function codeMessage(code: Code): string {
  return CODE_MESSAGES[code]
}

export function formatFault(error: unknown): string {
  if (error && typeof error === 'object' && 'code' in error) {
    const fault = error as Fault
    if (fault.code === 'conflict' && fault.owner) {
      return `Already assigned to ${bindingTargetLabel(fault.owner)}.`
    }
    if (fault.code in CODE_MESSAGES) {
      return CODE_MESSAGES[fault.code]
    }
  }
  return 'Request failed. Try again.'
}

export function isFault(error: unknown): error is Fault {
  return Boolean(error && typeof error === 'object' && 'code' in error)
}
